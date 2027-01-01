use crate::appearance::Icon as DialogIcon;
use crate::dialogs::{self, Dialog};
use crate::tooltip::TooltipExt as _;
#[path = "about_ui.rs"]
mod about_ui;
#[path = "album_workspace.rs"]
mod album_workspace;
#[path = "app_menu.rs"]
mod app_menu;
#[cfg(all(target_os = "macos", debug_assertions))]
#[path = "capture_buffer_test.rs"]
mod capture_buffer_test;
#[path = "capture_hotkey_ui.rs"]
mod capture_hotkey_ui;
#[path = "capture_launcher.rs"]
mod capture_launcher;
#[path = "capture_output.rs"]
mod capture_output;
#[path = "capture_session.rs"]
mod capture_session;
#[path = "capture_start.rs"]
mod capture_start;
#[path = "commands.rs"]
mod commands;
#[path = "discovery.rs"]
mod discovery;
#[path = "video/frame_annotation.rs"]
mod frame_annotation;
#[path = "help_ui.rs"]
mod help_ui;
#[path = "screen_text.rs"]
mod screen_text;
#[path = "scroll_review.rs"]
mod scroll_review;
#[path = "step_recorder.rs"]
mod step_recorder;
#[path = "updates_ui.rs"]
mod updates_ui;
#[path = "video_session.rs"]
pub(crate) mod video_session;
#[cfg(any(target_os = "windows", test))]
#[path = "video/windows_controls.rs"]
mod windows_controls;
#[cfg(any(target_os = "windows", test))]
#[path = "video/windows_project.rs"]
mod windows_project;
#[cfg(target_os = "windows")]
#[path = "video/windows_timeline.rs"]
mod windows_timeline;
#[path = "workspace_header.rs"]
mod workspace_header;
use crate::{
    appearance::{self, Icon},
    capture::{self, DisplayInfo},
    desktop::{DesktopEvent, DesktopIntegration},
    document::{self, Document, EditHistory},
    editor::EditorState,
    export::{self, ExportFormat},
    export_panel::{SaveAsPanel, SaveFormat},
    library_panel::{LibraryAction, LibraryPanel},
    privacy_preview::PrivacyPreview,
    render,
    selection::{self, CaptureShape},
    storage::{self, Settings},
};
use capture_output::CaptureOutput;
use capture_session::{CapturedFrame, ScrollMode, ScrollSession, SelectionSession};
use chrono::{DateTime, Local};
use eframe::egui::{
    self, Color32, Pos2, Rect, Stroke, Vec2, ViewportCommand, viewport::WindowLevel,
};
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

enum WorkEvent {
    Album(album_workspace::Event),
    Recovery(crate::recovery::Event),
    ProjectLibraryReady(Result<crate::project_store::Migration, String>),
    LegacyCapturesRetired(Vec<String>),
    Displays(Result<Vec<DisplayInfo>, String>),
    Captured(
        u64,
        DateTime<Local>,
        Result<capture_start::Snapshots, String>,
    ),
    WindowCaptured(
        u64,
        DisplayInfo,
        capture_session::WindowCaptureRequest,
        Rect,
        DateTime<Local>,
        Result<image::RgbaImage, String>,
    ),
    ScrollSection(
        u64,
        Box<crate::scroll_capture::Stitcher>,
        Result<bool, String>,
        bool,
    ),
    ScrollReview(Result<Box<scroll_review::Review>, String>),
    CaptureFinished(Result<CaptureOutput, String>),
    #[cfg(test)]
    Opened(PathBuf, bool, Result<Document, String>),
    MissingOpen(PathBuf),
    Prepared(
        PathBuf,
        Result<crate::image_loading::PreparedDocument, String>,
    ),
    PrintPrepared(Result<crate::printing::Prepared, String>),
    ProjectSaved(PathBuf, document::EditState, Result<(), String>),
    Exported(PathBuf, ExportFormat, Result<(), String>),
    ClipboardImage(Result<image::RgbaImage, String>),
    FileCopied(PathBuf, Result<[u32; 2], String>),
    Files(crate::library_files::Outcome),
    TrashRestored(Box<trash_history::Restored>),
    StoragePrepared(Result<crate::storage_move::PreparedMove, String>),
    StorageProgress(usize, usize),
    StorageFinished(usize, Vec<String>),
    VideoFrameOpened(frame_annotation::Request, Result<Document, String>),
    VideoFrameArtwork(
        frame_annotation::Request,
        i64,
        Result<frame_annotation::Artwork, String>,
    ),
    #[cfg(target_os = "windows")]
    WindowsVideoRendered(Result<windows_timeline::Rendered, String>),
}

#[cfg(test)]
#[path = "dialog_tests.rs"]
mod dialog_tests;
#[path = "file_browser.rs"]
mod file_browser;
#[path = "home.rs"]
mod home;
#[path = "print_ui.rs"]
mod print_ui;
#[path = "project_session.rs"]
mod project_session;
#[path = "recent_history.rs"]
mod recent_history;
#[path = "recovery_ui.rs"]
mod recovery_ui;
#[path = "save_dialog.rs"]
mod save_dialog;
#[path = "trash_history.rs"]
mod trash_history;
use file_browser::FileDialog;

#[derive(Clone)]
enum PendingAction {
    AlbumEntry(PathBuf, u64),
    Recover(PathBuf),
    OpenCapture(CaptureOutput),
    Open,
    OpenProject,
    Create(crate::templates::Spec),
    OpenPath { path: PathBuf, edit: bool },
    Quit,
    Files(crate::library_files::Operation),
    MoveToAlbum(PathBuf, Vec<PathBuf>),
    RestoreAlbumProjects(PathBuf, std::collections::BTreeSet<u64>),
}

struct Selection {
    missing_display: bool,
    display: DisplayInfo,
    image: image::RgbaImage,
    texture: egui::TextureHandle,
    captured_at: DateTime<Local>,
    drag: capture_session::RegionDrag,
    toolbar: capture_session::CaptureToolbar,
    multi: capture_session::MultiRegions,
    region_shape: capture_session::ShapeDraft,
    mode: capture::CaptureMode,
    return_hidden: bool,
    placement_frames: u8,
    reveal_time: Option<f64>,
    shade_started_at: Option<f64>,
    windows: Vec<capture::WindowInfo>,
    window_id: Option<u32>,
    hover_cycle: usize,
    magnifier_preview: crate::capture_magnifier::CaptureMagnifier,
    pointer_ready: bool,
    #[cfg(target_os = "macos")]
    webcam: video_session::WebcamSetup,
    scroll_setup: Option<capture_session::ScrollSetup>,
    video_panel: Option<video_session::VideoPanel>,
    video_target: video_session::VideoTarget,
}

/// Keep geometry in desktop units, independent of the capture window's DPI:
/// physical pixels on Windows and Quartz points on macOS.
#[derive(Clone, Copy)]
struct WindowPlacement {
    outer_position: Pos2,
    inner_size: Vec2,
    maximized: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    Home,
    Capture,
    Library,
    Viewer,
    Editor,
    VideoStart,
    Video,
    Create,
    Albums,
    NewAlbum,
    Album,
}

pub struct MyImageApp {
    commands: commands::Palette,
    discovery: discovery::Search,
    steps: step_recorder::Steps,
    external_open_inbox: Option<crate::external_open::Inbox>,
    external_open_request: Option<crate::external_open::Request>,
    about_open: bool,
    updates: crate::updates::State,
    appearance_open: bool,
    settings_tab: app_menu::SettingsTab,
    guide_open: bool,
    help: help_ui::HelpCenter,
    capture_hotkey_editor: Option<capture_hotkey_ui::State>,
    source_textures: crate::texture_cache::SourceTextures,
    browser_active: bool,
    browser_idle_until: Option<std::time::Instant>,
    recovery: recovery_ui::RecoveryState,
    settings: Settings,
    startup: crate::startup::Preference,
    #[cfg(target_os = "macos")]
    _termination_guard: Option<crate::desktop::TerminationGuard>,
    #[cfg(target_os = "macos")]
    application_menu: Option<crate::desktop::ApplicationMenu>,
    desktop: Option<DesktopIntegration>,
    capture_launcher: Option<capture_launcher::Launcher>,
    screen_text: screen_text::State,
    desktop_rx: mpsc::Receiver<DesktopEvent>,
    desktop_tx: mpsc::Sender<DesktopEvent>,
    work_rx: mpsc::Receiver<WorkEvent>,
    work_tx: mpsc::Sender<WorkEvent>,
    hidden: Arc<AtomicBool>,
    initialized: bool,
    background_start: bool,
    quitting: bool,
    quit_after_work: bool,
    pending_action: Option<PendingAction>,
    file_dialog: Option<FileDialog>,
    save_dialog: Option<save_dialog::PendingSave>,
    after_save: Option<PendingAction>,
    allow_discard: bool,
    displays: Vec<DisplayInfo>,
    shape: CaptureShape,
    view: View,
    generation: u64,
    capture_requested: bool,
    pending_capture: Option<bool>,
    capture_cancel: Option<Arc<AtomicBool>>,
    capture_copy_retry: Option<CaptureOutput>,
    captures_awaiting_save: VecDeque<CaptureOutput>,
    selection: Option<SelectionSession>,
    scroll_review: Option<Box<scroll_review::Review>>,
    scroll_session: Option<ScrollSession>,
    recording: Option<video_session::Recording>,
    frame_reference: Option<frame_annotation::Reference>,
    video_path: Option<PathBuf>,
    video_bounds: Option<egui::Rect>,
    #[cfg(target_os = "windows")]
    video_player: Option<video_session::WindowsPlayer>,
    #[cfg(target_os = "windows")]
    video_open_pending: bool,
    #[cfg(target_os = "windows")]
    windows_timeline: windows_timeline::Timeline,
    busy: bool,
    opening_image: bool,
    recent_browse_forward: bool,
    open_transition: crate::open_transition::OpenTransition,
    error: Option<String>,
    status: String,
    last_image: Option<Arc<image::RgbaImage>>,
    last_texture: Option<egui::TextureHandle>,
    app_icon: egui::TextureHandle,
    calico: crate::calico_play::CalicoPlay,
    last_path: Option<PathBuf>,
    document: Option<Document>,
    project_path: Option<PathBuf>,
    project_session: project_session::ProjectSession,
    history: EditHistory,
    recent_revision: u64,
    editor: EditorState,
    library: LibraryPanel,
    image_loader: Option<crate::image_loading::Loader>,
    remaining_recents_after_trash: Option<std::collections::VecDeque<PathBuf>>,
    deleted: Vec<trash_history::Undo>,
    undo_trash: Option<trash_history::Undo>,
    create_panel: crate::templates::CreatePanel,
    albums: album_workspace::State,
    draft_title: String,
    save_as_panel: SaveAsPanel,
    print_ready: Option<crate::printing::Prepared>,
    print_job: Option<crate::printing::Job>,
    privacy_preview: PrivacyPreview,
    zoom: f32,
    fit: bool,
    editor_placement: Option<WindowPlacement>,
    restore_frames_left: u8,
    demo: bool,
}

impl MyImageApp {
    fn paste_new_image(&mut self, ctx: &egui::Context) {
        if self.busy || self.document.is_some() {
            return;
        }
        self.busy = true;
        self.status = "Pasting image…".into();
        let tx = self.work_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(WorkEvent::ClipboardImage(
                crate::image_clipboard::read_image(),
            ));
            ctx.request_repaint();
        });
    }
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        background: bool,
        hidden: Arc<AtomicBool>,
    ) -> Self {
        let demo = std::env::args().any(|arg| arg == "--demo")
            || std::env::var_os("MYIMAGE_DEMO").is_some();
        Self::with_context(&cc.egui_ctx, background, hidden, demo)
    }

    fn with_context(
        ctx: &egui::Context,
        background: bool,
        hidden: Arc<AtomicBool>,
        demo: bool,
    ) -> Self {
        let (desktop_tx, desktop_rx) = mpsc::channel();
        let (work_tx, work_rx) = mpsc::channel();
        let (mut settings, error) = match if demo {
            Ok(Settings::default())
        } else {
            storage::load_settings()
        } {
            Ok(value) => (value, None),
            Err(error) => (Settings::default(), Some(error)),
        };
        #[cfg(mac_app_store)]
        let error = if !demo && error.is_none() {
            crate::mac_store::restore(&settings.output_dir, &mut settings.library_bookmark)
                .err()
                .map(|e| format!("Choose your capture folder again in Settings. {e}"))
        } else {
            error
        };
        if demo {
            settings.output_dir = std::env::temp_dir().join("MyImage-demo");
            #[cfg(all(target_os = "macos", debug_assertions))]
            if let Some(directory) = capture_buffer_test::output_dir() {
                settings.output_dir = directory.clone();
            }
        }
        let shape = match settings.shape.as_str() {
            "rounded" => CaptureShape::RoundedRectangle,
            "ellipse" => CaptureShape::Ellipse,
            _ => CaptureShape::Rectangle,
        };
        settings.recent_files.truncate(24);
        appearance::apply(ctx);
        appearance::set_workspace(ctx, settings.workspace_style, settings.gui_finish);
        crate::icon_style::set(ctx, settings.icon_style);
        ctx.set_zoom_factor(settings.ui_text_size.factor());
        ctx.options_mut(|options| options.zoom_with_keyboard = false);
        let app_icon = load_texture(
            ctx,
            "app-menu-calico",
            &image::load_from_memory(include_bytes!(
                "../assets/branding/myimage-app-icon-256.png"
            ))
            .expect("bundled app icon is valid PNG")
            .into_rgba8(),
        );
        let library = LibraryPanel::with_preferences(settings.library.clone());
        let mut editor = EditorState::with_presets(storage::preset_library_path(demo));
        editor.set_tool_preferences(settings.editor_tools.clone());
        editor.set_inspector_preferences(settings.editor_inspector);
        editor.set_toolbar(
            settings.editor_toolbar.clone(),
            settings.toolbar_layout_version,
        );
        editor.set_toolbar_order(settings.editor_tool_order.clone());
        Self {
            commands: Default::default(),
            discovery: Default::default(),
            steps: Default::default(),
            external_open_inbox: None,
            external_open_request: None,
            about_open: false,
            updates: crate::updates::State::new(&settings.updates, settings.guide_version > 0),
            appearance_open: false,
            settings_tab: Default::default(),
            capture_hotkey_editor: None,
            guide_open: !background && settings.guide_version < crate::onboarding::VERSION,
            help: help_ui::HelpCenter::default(),
            source_textures: Default::default(),
            browser_active: false,
            browser_idle_until: None,
            recovery: Default::default(),
            settings,
            startup: Default::default(),
            #[cfg(target_os = "macos")]
            _termination_guard: None,
            #[cfg(target_os = "macos")]
            application_menu: None,
            desktop: None,
            capture_launcher: None,
            screen_text: Default::default(),
            desktop_rx,
            desktop_tx,
            work_rx,
            work_tx,
            hidden,
            initialized: false,
            background_start: background,
            quitting: false,
            quit_after_work: false,
            pending_action: None,
            file_dialog: None,
            save_dialog: None,
            after_save: None,
            allow_discard: false,
            displays: Vec::new(),
            shape,
            view: View::Home,
            generation: 0,
            capture_requested: false,
            pending_capture: None,
            capture_cancel: None,
            capture_copy_retry: None,
            captures_awaiting_save: VecDeque::new(),
            selection: None,
            scroll_review: None,
            scroll_session: None,
            recording: None,
            frame_reference: None,
            video_path: None,
            video_bounds: None,
            #[cfg(target_os = "windows")]
            video_player: None,
            #[cfg(target_os = "windows")]
            video_open_pending: false,
            #[cfg(target_os = "windows")]
            windows_timeline: Default::default(),
            busy: false,
            opening_image: false,
            recent_browse_forward: true,
            open_transition: Default::default(),
            error,
            status: "Ready to edit".into(),
            last_image: None,
            last_texture: None,
            app_icon,
            calico: Default::default(),
            last_path: None,
            document: None,
            project_path: None,
            project_session: Default::default(),
            history: EditHistory::new(document::EditState::default()),
            recent_revision: 0,
            editor,
            library,
            image_loader: None,
            remaining_recents_after_trash: None,
            deleted: Vec::new(),
            undo_trash: None,
            create_panel: Default::default(),
            albums: Default::default(),
            draft_title: "Untitled image".into(),
            save_as_panel: SaveAsPanel::default(),
            print_ready: None,
            print_job: None,
            privacy_preview: PrivacyPreview::default(),
            zoom: 1.0,
            fit: true,
            editor_placement: None,
            restore_frames_left: 0,
            demo,
        }
    }

    fn remember_recent(&mut self, path: PathBuf) {
        self.library.unhide_recent(&path);
        storage::remember_recent(&mut self.settings, path);
        self.persist_settings();
    }
    fn open_project(&mut self, ctx: &egui::Context) {
        if self.busy
            || self.save_as_panel.open
            || self.editor.has_modal()
            || !self.can_replace_image(ctx, PendingAction::OpenProject)
        {
            return;
        }
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Open editable project")
            .add_filter(
                "Editable projects",
                &["myimage", "snagx", crate::album::EXTENSION],
            )
            .add_filter(format!("{} project", crate::branding::NAME), &["myimage"])
            .add_filter("Snagit project", &["snagx"])
            .pick_file()
        {
            self.begin_open(ctx, path, true);
        }
    }

    fn open_video(&mut self, ctx: &egui::Context) {
        let extensions = &["mp4", "mov", "bedizvideo"];
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Open video")
            .add_filter("Video files", extensions)
            .pick_file()
        {
            self.open_video_path(ctx, path);
        }
    }

    fn show_video_capture(&mut self) {
        if self.settings.capture_mode != capture::CaptureMode::Video {
            self.settings.capture_mode = capture::CaptureMode::Video;
            self.persist_settings();
        }
        self.view = View::Capture;
    }

    fn open_video_path(&mut self, ctx: &egui::Context, path: PathBuf) {
        if self.editing_video_frame() {
            return;
        }
        #[cfg(target_os = "macos")]
        {
            frame_annotation::connect(ctx, self.work_tx.clone());
            match video_session::play(&path, true) {
                Ok(true) => {}
                Ok(false) => return,
                Err(error) => {
                    self.error = Some(error);
                    return;
                }
            }
        }
        #[cfg(target_os = "windows")]
        match self.load_windows_video(&path) {
            Ok(true) => {}
            Ok(false) => return,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        }
        self.finish_edit();
        if crate::library::is_recording(&path) && !self.settings.recent_files.contains(&path) {
            self.remember_recent(path.clone());
        }
        self.video_path = Some(path);
        self.view = View::Video;
        self.show(ctx);
        ctx.request_repaint();
    }

    fn create_image(&mut self, ctx: &egui::Context, spec: crate::templates::Spec) {
        if self.busy
            || self.editor.has_modal()
            || self.save_as_panel.open
            || !self.can_replace_image(ctx, PendingAction::Create(spec.clone()))
        {
            return;
        }
        match crate::templates::build(&spec) {
            Ok(document) => {
                self.install_document(document, None);
                self.last_path = None;
                self.draft_title = if spec.title.is_empty() {
                    "Untitled image".into()
                } else {
                    spec.title
                };
                self.view = View::Editor;
                self.status = "Image created · placeholders and text remain editable".into();
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn refresh_displays(&self, ctx: &egui::Context) {
        let tx = self.work_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(WorkEvent::Displays(capture::displays()));
            crate::runtime::wake_root(&ctx);
        });
    }

    fn persist_settings(&mut self) {
        if let Some(preferences) = self.editor.take_inspector_preferences_change() {
            self.settings.editor_inspector = preferences;
        }
        if let Some(preferences) = self.editor.take_tool_preferences_change() {
            self.settings.editor_tools = preferences;
        }
        if self.demo {
            return;
        }
        self.settings.shape = match self.shape {
            CaptureShape::Rectangle => "rectangle",
            CaptureShape::RoundedRectangle => "rounded",
            CaptureShape::Ellipse => "ellipse",
        }
        .into();
        if let Err(error) = storage::save_settings(&self.settings) {
            self.error = Some(error);
        }
    }

    fn choose_library_folder(&mut self) {
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Choose storage folder for captures and projects")
            .set_directory(&self.settings.output_dir)
            .pick_folder()
        {
            if folder == self.settings.output_dir {
                #[cfg(mac_app_store)]
                match crate::mac_store::bookmark(&folder) {
                    Ok(data) => {
                        self.settings.library_bookmark = data;
                        self.persist_settings();
                    }
                    Err(err) => self.error = Some(err),
                }
                return;
            }
            self.file_dialog = Some(FileDialog::ChangeStorage {
                destination: folder,
                move_existing: true,
            });
        }
    }

    fn hide(&mut self, ctx: &egui::Context) {
        self.calico.stop();
        if self.desktop.is_none() {
            return;
        }
        self.finish_edit();
        self.open_transition.clear();
        self.source_textures.clear();
        self.save_as_panel.open = false;
        self.remember_window(ctx);
        self.last_texture = None;
        self.privacy_preview.clear();
        self.library.release_textures();
        render::release_previews(ctx);
        if let Some(loader) = &self.image_loader {
            loader.clear();
        }
        self.hidden.store(true, Ordering::Relaxed);
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    }

    fn hide_during_capture(&mut self, ctx: &egui::Context) {
        // Capture only conceals the editor temporarily. Keep its bounded
        // caches so existing Recents do not reload when the editor returns.
        // Explicit backgrounding still uses hide() to release caches.
        self.calico.stop();
        self.remember_window(ctx);
        self.hidden.store(true, Ordering::Relaxed);
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    }

    fn show(&mut self, ctx: &egui::Context) {
        // Also restores opacity after capture cancellation, capture errors, or
        // returning from the background following a completed capture.
        if !self.synthetic_capture() {
            crate::capture_window::reveal_after_paint(crate::branding::NAME);
        }
        if let Some(desktop) = &self.desktop {
            desktop.reveal_application();
        }
        self.hidden.store(false, Ordering::Relaxed);
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }

    fn recording_active(&self) -> bool {
        self.recording.is_some()
    }

    fn synthetic_capture(&self) -> bool {
        #[cfg(all(target_os = "macos", debug_assertions))]
        if capture_buffer_test::output_dir().is_some() {
            return false;
        }
        self.demo
    }

    fn begin_capture(&mut self, ctx: &egui::Context) {
        if self.scroll_review.is_some() {
            self.show(ctx);
            return;
        }
        if self.steps.active() {
            self.steps.pause();
            ctx.request_repaint();
            return;
        }
        self.library.organizer = None;
        self.steps.setup = false;
        self.commands.open = false;
        if self.discovery.open {
            self.discovery = Default::default();
        }
        if self.quitting || self.quit_after_work {
            return;
        }
        self.close_capture_launcher(ctx);
        if let Some(recording) = &mut self.recording {
            recording.focus(ctx);
            return;
        }
        self.calico.stop();
        if self.scroll_session.is_some() {
            self.capture_scroll_section(ctx);
            return;
        }
        if let Some(selection) = &self.selection {
            selection.focus(ctx);
            return;
        }
        if self.pending_capture.is_some() {
            return;
        }
        // File operations and native sheets can finish by replacing the document
        // or showing a window. Wait for those completions before starting capture.
        if self.busy {
            self.capture_requested = true;
            return;
        }
        if self.screen_text.open {
            self.focus_screen_text(ctx);
            return;
        }
        self.capture_requested = false;
        self.help.open = false;
        self.about_open = false;
        self.updates.open = false;
        self.appearance_open = false;
        self.guide_open = false;
        if !self.capture_keeps_workspace() {
            self.finish_edit();
        }
        let fixed_display = if self.settings.capture_all_displays {
            None
        } else {
            self.settings.display_id
        };
        let demo = self.synthetic_capture();
        let demo_displays = (demo && !self.displays.is_empty()).then(|| self.displays.clone());
        // A preflight permission hint can be stale after a local rebuild.
        // ScreenCaptureKit enforces access on this explicit capture action and
        // returns a real permission error; there is no partial-image fallback.
        self.error = None;
        let was_hidden = self.hidden.load(Ordering::Relaxed);
        self.remember_window(ctx);
        self.pending_capture = Some(was_hidden);
        self.generation += 1;
        let generation = self.generation;
        let cancel = Arc::new(AtomicBool::new(false));
        self.capture_cancel = Some(cancel.clone());
        if !demo {
            crate::capture_window::hide_before_capture();
        }
        self.hidden.store(true, Ordering::Relaxed);
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        let tx = self.work_tx.clone();
        let ctx = ctx.clone();
        let delay = self.settings.delay_seconds;
        let pointer = self.settings.include_pointer
            && self.settings.capture_mode != capture::CaptureMode::Text;
        let mode = self.settings.capture_mode;
        self.shape = CaptureShape::Rectangle;
        log::info!("Capture requested: {:?}", fixed_display);
        std::thread::spawn(move || {
            // Capture every target before showing any overlay, so no capture
            // contains MyImage or an overlay from another display.
            // ScreenCaptureKit excludes our application explicitly on Mac.
            // GDI still needs time for the hidden editor to leave the desktop.
            let settle = if cfg!(target_os = "macos") { 0 } else { 250 };
            std::thread::sleep(Duration::from_millis(settle) + Duration::from_secs(delay.into()));
            if cancel.load(Ordering::Acquire) {
                return;
            }
            let at = Local::now();
            let result = (|| {
                // Discover displays even if the startup list was empty, and
                // use geometry from after the delay. Fixed targets only follow
                // verified mirrors.
                let (displays, skipped) = match demo_displays {
                    Some(displays) => (displays, 0),
                    None => capture::discover_displays()?,
                };
                let targets = capture::capture_targets(&displays, fixed_display);
                let _ = tx.send(WorkEvent::Displays(Ok(displays)));
                let mut batch =
                    capture_start::start(targets?, mode, demo, pointer, cancel.clone())?;
                if fixed_display.is_none() {
                    batch.unavailable += skipped;
                }
                Ok(batch)
            })();
            if cancel.load(Ordering::Acquire) {
                return;
            }
            let _ = tx.send(WorkEvent::Captured(generation, at, result));
            crate::runtime::wake_root(&ctx);
        });
    }

    /// Leave editor drafts and pending choices alone while capturing. A still
    /// image taken in this state can be delivered to the Library independently.
    fn capture_keeps_workspace(&self) -> bool {
        self.editing_video_frame()
            || self.recovery.prompt
            || self.capture_hotkey_editor.is_some()
            || self.pending_action.is_some()
            || self.file_dialog.is_some()
            || self.save_as_panel.open
            || self.editor.keeps_capture_workspace()
    }

    fn desktop_units_per_point(ctx: &egui::Context) -> f32 {
        if cfg!(target_os = "windows") {
            ctx.pixels_per_point()
        } else {
            ctx.zoom_factor()
        }
    }

    fn remember_window(&mut self, ctx: &egui::Context) {
        // Never replace the editor's geometry with the full-display overlay,
        // including frames in which its asynchronous restoration is underway.
        if cfg!(target_os = "macos")
            || self.selection.is_some()
            || self.scroll_session.is_some()
            || self.pending_capture.is_some()
            || self.restore_frames_left > 0
            || (self.hidden.load(Ordering::Relaxed) && self.editor_placement.is_some())
        {
            return;
        }
        let geometry = ctx.input(|input| {
            let viewport = input.viewport();
            if viewport.minimized == Some(true) {
                return None;
            }
            Some((
                viewport.outer_rect?,
                viewport.inner_rect?,
                viewport.maximized.unwrap_or(false),
            ))
        });
        let Some((outer, inner, maximized)) = geometry else {
            return;
        };
        if !outer.is_finite() || !inner.is_finite() || inner.width() <= 0.0 || inner.height() <= 0.0
        {
            return;
        }
        if maximized && let Some(placement) = &mut self.editor_placement {
            // Preserve the last normal bounds so unmaximizing after a capture
            // returns to the user's original window size as well.
            placement.maximized = true;
        } else {
            let units_per_point = Self::desktop_units_per_point(ctx);
            self.editor_placement = Some(WindowPlacement {
                outer_position: outer.min * units_per_point,
                inner_size: inner.size() * units_per_point,
                maximized,
            });
        }
    }

    fn apply_window_restoration(&mut self, ctx: &egui::Context) {
        if self.restore_frames_left == 0 {
            return;
        }
        if self.restore_frames_left == 1 {
            // Apply the minimum after moving back, using the editor display's
            // DPI instead of imposing the capture display's physical minimum.
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(980.0, 640.0)));
        }
        if let Some(placement) = self.editor_placement {
            let units_per_point = Self::desktop_units_per_point(ctx);
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(
                placement.inner_size / units_per_point,
            ));
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(
                placement.outer_position / units_per_point,
            ));
            if self.restore_frames_left == 1 && placement.maximized {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            }
        } else {
            // Only used if the platform did not report initial window geometry.
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(1200.0, 800.0)));
        }
        self.restore_frames_left -= 1;
        // The extra pass also lets native geometry settle after the last
        // command. Explicit wakeups continue working when returning to tray.
        ctx.request_repaint();
    }

    fn restore_window(&mut self, ctx: &egui::Context, hide: bool) {
        // Mac capture surfaces are separate native windows. The editor retains
        // its frame and styles while hidden, including across full-screen Spaces.
        if !cfg!(target_os = "macos") {
            ctx.send_viewport_cmd(ViewportCommand::Title(crate::branding::NAME.into()));
            if cfg!(target_os = "windows") {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            }
            ctx.send_viewport_cmd(ViewportCommand::Decorations(true));
            ctx.send_viewport_cmd(ViewportCommand::Resizable(true));
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
            self.restore_frames_left = 4;
            self.apply_window_restoration(ctx);
        }
        if hide {
            if !cfg!(target_os = "macos") || !self.hidden.load(Ordering::Relaxed) {
                self.hide_during_capture(ctx);
            }
        } else {
            self.show(ctx);
        }
    }

    fn cancel_selection(&mut self, ctx: &egui::Context) {
        if let Some(selection) = self.selection.take() {
            selection.close(ctx);
            self.restore_window(ctx, selection.return_hidden);
            self.status = "Capture canceled".into();
        }
    }

    fn accept_selection(
        &mut self,
        ctx: &egui::Context,
        selection: Selection,
        rect: selection::PixelRect,
    ) {
        if selection.mode == capture::CaptureMode::Text {
            self.queue_screen_text(ctx, move || {
                selection::crop_owned_selection(selection.image, rect, CaptureShape::Rectangle, 0)
            });
            return;
        }
        if selection.mode == capture::CaptureMode::Scrolling {
            self.start_scroll_session(
                ctx,
                selection,
                rect,
                capture_session::ScrollPlan::Manual(ScrollMode::Vertical),
            );
            return;
        }
        if selection.mode == capture::CaptureMode::Video {
            let mut selection = selection;
            self.start_recording(ctx, &mut selection, rect, None);
            return;
        }
        let shape = if selection.mode == capture::CaptureMode::Region {
            CaptureShape::Rectangle
        } else {
            self.shape
        };
        let radius = self.settings.corner_radius;
        self.queue_capture_output(ctx, selection.captured_at, move || {
            selection::crop_owned_selection(selection.image, rect, shape, radius)
        });
    }

    fn open_image(&mut self, ctx: &egui::Context) {
        if self.busy || self.save_as_panel.open || self.editor.has_modal() {
            return;
        }
        if !self.can_replace_image(ctx, PendingAction::Open) {
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .add_filter(
                "Images and editable projects",
                &[
                    "myimage",
                    "snagx",
                    "png",
                    "jpg",
                    "jpeg",
                    "webp",
                    "bmp",
                    "tif",
                    "tiff",
                    "gif",
                    "heif",
                    "heic",
                    crate::album::EXTENSION,
                ],
            )
            .add_filter(format!("{} projects", crate::branding::NAME), &["myimage"])
            .add_filter("Snagit projects", &["snagx"])
            .add_filter(
                "Images",
                &[
                    "png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "gif", "heif", "heic",
                ],
            )
            .pick_file()
        else {
            return;
        };
        self.begin_open(ctx, path, true);
    }

    fn open_path(&mut self, ctx: &egui::Context, path: PathBuf, edit: bool) {
        if self.busy
            || self.editing_video_frame()
            || self.save_as_panel.open
            || self.editor.has_modal()
        {
            return;
        }
        if video_session::is_video_path(&path) {
            self.open_video_path(ctx, path);
            return;
        }
        if !self.can_replace_image(
            ctx,
            PendingAction::OpenPath {
                path: path.clone(),
                edit,
            },
        ) {
            return;
        }
        self.begin_open(ctx, path, edit);
    }

    pub(crate) fn external_open(
        &mut self,
        inbox: Option<crate::external_open::Inbox>,
        demo_path: Option<PathBuf>,
        watcher_error: Option<String>,
    ) {
        self.external_open_inbox = inbox;
        self.external_open_request = demo_path.map(crate::external_open::Request::Open);
        if let Some(error) = watcher_error {
            self.error = Some(format!("External file open unavailable: {error}"));
        }
    }

    fn poll_external_open(&mut self, ctx: &egui::Context) {
        use crate::external_open::Request;

        let incoming = self
            .external_open_inbox
            .as_mut()
            .and_then(crate::external_open::Inbox::take_latest);
        #[cfg(target_os = "macos")]
        let incoming = crate::external_open::take_file_open()
            .map(Request::Open)
            .or(incoming);
        let arrived = incoming.is_some();
        if let Some(request) = incoming
            && (!matches!(request, Request::Show) || self.external_open_request.is_none())
        {
            self.external_open_request = Some(request);
        }
        if self.external_open_request.is_none()
            || self.pending_capture.is_some()
            || self.selection.is_some()
            || self.scroll_session.is_some()
            || self.quitting
            || self.quit_after_work
        {
            return;
        }
        if arrived || self.hidden.load(Ordering::Relaxed) {
            self.show(ctx);
        }
        if self.busy
            || self.editing_video_frame()
            || !self.workspace_unobscured()
            || self.editor.has_modal()
        {
            return;
        }
        if let Some(Request::Open(path)) = self.external_open_request.take() {
            self.open_path(ctx, path, true);
        }
    }

    fn linked_project(&self, path: &std::path::Path) -> Option<&PathBuf> {
        if is_project_path(path) {
            return None;
        }
        self.settings
            .project_sources
            .get(&crate::project_store::source_key(path))
    }

    fn begin_open(&mut self, ctx: &egui::Context, path: PathBuf, _edit: bool) {
        if crate::album::is_album(&path) {
            self.begin_open_album(ctx, path);
            return;
        }
        let path = self
            .linked_project(&path)
            .filter(|p| p.is_file())
            .cloned()
            .unwrap_or(path);
        if self.image_loader.is_none() {
            let tx = self.work_tx.clone();
            let worker_ctx = ctx.clone();
            match crate::image_loading::Loader::start(move |path, result| {
                let event = if result.is_err() && crate::library_files::is_missing(&path) {
                    WorkEvent::MissingOpen(path)
                } else {
                    WorkEvent::Prepared(path, result)
                };
                let _ = tx.send(event);
                worker_ctx.request_repaint();
            }) {
                Ok(loader) => self.image_loader = Some(loader),
                Err(error) => {
                    self.error = Some(error);
                    return;
                }
            }
        }
        let side = ctx.input(|i| i.max_texture_side).max(1) as u32;
        match self.image_loader.as_ref().unwrap().open(path, side) {
            Ok(()) => {
                self.busy = true;
                self.opening_image = true;
                self.open_transition.clear();
                self.status = "Opening image…".into();
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn finish_edit(&mut self) {
        if let Some(preferences) = self.editor.take_inspector_preferences_change() {
            self.settings.editor_inspector = preferences;
            self.persist_settings();
        }
        if let Some(document) = &mut self.document {
            self.editor.finish_gesture(document, &mut self.history);
        }
        if let Some(preferences) = self.editor.take_tool_preferences_change() {
            self.settings.editor_tools = preferences;
            self.persist_settings();
        }
    }

    fn install_document(&mut self, document: Document, project_path: Option<PathBuf>) {
        self.clear_recovery();
        self.install_document_state(document, project_path);
    }

    fn clear_current_image(&mut self) {
        self.clear_recovery();
        self.albums.editing = None;
        self.document = None;
        self.project_path = None;
        self.last_path = None;
        self.last_image = None;
        self.last_texture = None;
        self.history = EditHistory::new(document::EditState::default());
        self.editor.reset();
        self.privacy_preview.clear();
    }

    fn install_document_state(&mut self, document: Document, project_path: Option<PathBuf>) {
        self.albums.editing = None;
        self.opening_image = false;
        self.open_transition.clear();
        self.project_session = Default::default();
        self.last_image = Some(Arc::clone(&document.image));
        self.last_texture = None;
        self.privacy_preview.clear();
        self.history = EditHistory::new(document.edit_state());
        self.recent_revision = self.history.revision();
        self.document = Some(document);
        self.project_path = project_path;
        self.editor.reset();
        self.editor
            .reset_view_zoom(self.settings.editor_shrink_to_fit);
        self.fit = true;
    }

    fn save_project(&mut self, ctx: &egui::Context, save_as: bool) -> bool {
        if self.busy
            || self.document.is_none()
            || self.save_as_panel.open
            || self.editor.has_modal()
        {
            return false;
        }
        self.finish_edit();
        if !save_as && let Some(target) = self.albums.editing.clone() {
            self.save_album_entry(ctx, target);
            return true;
        }
        if !save_as && self.project_path.is_none() {
            let document = self.document.as_ref().unwrap().clone();
            let directory = storage::projects_folder(&self.settings);
            let stem = self
                .last_path
                .as_ref()
                .and_then(|p| p.file_stem())
                .and_then(|s| s.to_str())
                .unwrap_or(&self.draft_title)
                .to_owned();
            let tx = self.work_tx.clone();
            let ctx = ctx.clone();
            self.project_session.saving = true;
            self.busy = true;
            self.status = "Creating editable project…".into();
            std::thread::spawn(move || {
                let result = document::save_new_project(&document, &directory, &stem);
                let (path, result) = match result {
                    Ok(path) => (path, Ok(())),
                    Err(error) => (directory, Err(error)),
                };
                let _ = tx.send(WorkEvent::ProjectSaved(path, document.edit_state(), result));
                crate::runtime::wake_root(&ctx);
            });
            return true;
        }
        let path = if !save_as && self.project_path.is_some() {
            self.project_path.clone().unwrap()
        } else {
            let source = self.project_path.as_ref().or(self.last_path.as_ref());
            let directory =
                storage::project_save_directory(&self.settings, self.project_path.as_deref());
            if let Err(error) = std::fs::create_dir_all(&directory) {
                self.error = Some(format!(
                    "Cannot create project folder {}: {error}",
                    directory.display()
                ));
                return false;
            }
            let stem = source
                .and_then(|p| p.file_stem())
                .and_then(|s| s.to_str())
                .unwrap_or(&self.draft_title);
            let dialog = rfd::AsyncFileDialog::new()
                .set_directory(directory)
                .set_file_name(format!("{stem}.myimage"))
                .add_filter(
                    format!("Editable {} project", crate::branding::NAME),
                    &["myimage"],
                );
            self.choose_save_destination(ctx, dialog, save_dialog::SaveKind::Project);
            return true;
        };
        self.write_project(ctx, path, self.document.as_ref().unwrap().clone());
        true
    }

    fn write_project(&mut self, ctx: &egui::Context, path: PathBuf, document: Document) {
        let tx = self.work_tx.clone();
        let ctx = ctx.clone();
        self.project_session.saving = true;
        self.busy = true;
        self.status = "Saving editable project…".into();
        std::thread::spawn(move || {
            let result = document::save_project(&document, &path);
            let _ = tx.send(WorkEvent::ProjectSaved(path, document.edit_state(), result));
            crate::runtime::wake_root(&ctx);
        });
    }

    fn begin_save_as(&mut self) {
        if self.busy
            || self.document.is_none()
            || self.recovery.prompt
            || self.about_open
            || self.updates.open
            || self.appearance_open
            || self.capture_hotkey_editor.is_some()
            || self.guide_open
            || self.help.open
            || self.pending_action.is_some()
            || self.editor.has_modal()
        {
            return;
        }
        self.finish_edit();
        self.save_as_panel.options = self.settings.image_save.options();
        self.save_as_panel.begin();
    }

    fn save_image_copy(&mut self, ctx: &egui::Context) {
        if self.busy || self.document.is_none() {
            return;
        }
        self.finish_edit();
        self.save_as_panel.error = None;
        let options = self.save_as_panel.options;
        let format = options.format;
        let source = self.project_path.as_ref().or(self.last_path.as_ref());
        let directory = source
            .and_then(|p| p.parent())
            .map(std::path::Path::to_path_buf)
            .unwrap_or_else(|| self.settings.output_dir.clone());
        let stem = source
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled");
        let dialog = rfd::AsyncFileDialog::new()
            .set_title(format!("Save As {}", format.label()))
            .set_directory(directory)
            .set_file_name(format!("{stem}.{}", format.extension()))
            .add_filter(format.label(), format.extensions());
        self.choose_save_destination(ctx, dialog, save_dialog::SaveKind::Image(options));
    }

    fn perform_action(&mut self, ctx: &egui::Context, action: PendingAction, discard: bool) {
        self.allow_discard = discard;
        match action {
            PendingAction::AlbumEntry(path, id) => self.open_album_entry(ctx, path, id),
            PendingAction::Recover(id) => self.recover_entry(ctx, id),
            PendingAction::OpenCapture(output) => self.open_captured_image(ctx, output),
            PendingAction::Open => self.open_image(ctx),
            PendingAction::OpenProject => self.open_project(ctx),
            PendingAction::Create(spec) => self.create_image(ctx, spec),
            PendingAction::OpenPath { path, edit } => self.open_path(ctx, path, edit),
            PendingAction::Quit => self.request_quit(ctx),
            PendingAction::Files(op) => self.start_file_operation(ctx, op),
            PendingAction::MoveToAlbum(path, sources) => {
                self.move_library_projects(ctx, path, sources)
            }
            PendingAction::RestoreAlbumProjects(path, ids) => {
                self.restore_album_projects(ctx, path, ids)
            }
        }
        self.allow_discard = false;
    }

    fn handle_events(&mut self, ctx: &egui::Context) {
        self.poll_save_destination(ctx);
        while let Ok(event) = self.desktop_rx.try_recv() {
            if self.steps.active() {
                match event {
                    DesktopEvent::Capture | DesktopEvent::ToggleScrollPause => self.steps.pause(),
                    DesktopEvent::Quit => self.request_quit(ctx),
                    DesktopEvent::CancelCapture | DesktopEvent::FinishScrollCapture => {
                        self.steps.stop()
                    }
                    _ => {}
                }
                ctx.request_repaint();
                continue;
            }
            match event {
                DesktopEvent::Capture => self.begin_capture(ctx),
                DesktopEvent::CancelCapture => self.cancel_capture(ctx),
                DesktopEvent::ToggleScrollPause => {
                    if let Some(session) = &mut self.scroll_session
                        && session.uses_scroll_shortcuts()
                    {
                        session.toggle_pause();
                    }
                }
                DesktopEvent::FinishScrollCapture => {
                    if self
                        .scroll_session
                        .as_ref()
                        .is_some_and(ScrollSession::uses_scroll_shortcuts)
                    {
                        self.request_scroll_finish(ctx);
                    }
                }
                DesktopEvent::CapturePanel => self.toggle_capture_launcher(ctx),
                DesktopEvent::Help => self.open_help(ctx),
                DesktopEvent::Settings
                | DesktopEvent::About
                | DesktopEvent::WhatsNew
                | DesktopEvent::CheckUpdates => {
                    self.open_information_from_menu(ctx, event);
                }
                DesktopEvent::Reopen
                    if self.pending_capture.is_some() || self.selection.is_some() =>
                {
                    // Native activation can arrive while the editor is hidden
                    // for capture. Keep that capture alive and let placement
                    // finish before focusing its overlay.
                    if let Some(session) = &self.selection {
                        session.focus(ctx);
                    }
                    ctx.request_repaint();
                }
                DesktopEvent::Show
                | DesktopEvent::Reopen
                | DesktopEvent::CaptureSettings
                | DesktopEvent::Library => {
                    self.close_capture_launcher(ctx);
                    if let Some(recording) = &mut self.recording {
                        recording.focus(ctx);
                        continue;
                    }
                    if let Some(session) = &self.scroll_session {
                        session.focus(ctx);
                        continue;
                    }
                    if event == DesktopEvent::Reopen {
                        // A Dock click can reactivate an already visible window.
                        // Keep its workspace, edits and pending work in place.
                        self.show(ctx);
                        continue;
                    }
                    if self.selection.is_some() {
                        self.cancel_selection(ctx);
                    }
                    self.generation += 1;
                    if self.pending_capture.take().is_some() {
                        self.restore_window(ctx, false);
                    }
                    if let Some(cancel) = self.capture_cancel.take() {
                        cancel.store(true, Ordering::Release);
                    }
                    if !self.busy
                        && !self.editing_video_frame()
                        && self.capture_hotkey_editor.is_none()
                        && !self.guide_open
                        && !self.help.open
                        && !self.about_open
                        && !self.updates.open
                        && !self.appearance_open
                        && !self.recovery.prompt
                        && self.pending_action.is_none()
                        && self.file_dialog.is_none()
                        && !self.save_as_panel.open
                        && !self.editor.has_modal()
                    {
                        match event {
                            DesktopEvent::Show => {
                                self.finish_edit();
                                self.view = View::Editor;
                            }
                            DesktopEvent::CaptureSettings => {
                                self.finish_edit();
                                self.view = View::Capture;
                            }
                            DesktopEvent::Library => {
                                self.finish_edit();
                                self.view = View::Library;
                                self.library.refresh();
                            }
                            _ => {}
                        }
                    }
                    self.show(ctx);
                }
                DesktopEvent::Quit => {
                    self.request_quit(ctx);
                }
            }
        }
        while let Ok(event) = self.work_rx.try_recv() {
            match event {
                WorkEvent::VideoFrameOpened(request, result) => {
                    self.open_frame_reference(ctx, request, result)
                }
                WorkEvent::VideoFrameArtwork(request, duration, result) => {
                    self.frame_artwork_ready(ctx, request, duration, result)
                }
                #[cfg(target_os = "windows")]
                WorkEvent::WindowsVideoRendered(result) => self.windows_video_rendered(result),
                WorkEvent::Recovery(event) => self.recovery_event(ctx, event),
                WorkEvent::StoragePrepared(result) => {
                    self.storage_prepared(ctx, result);
                    if !self.busy && std::mem::take(&mut self.quit_after_work) {
                        self.request_quit(ctx);
                    }
                }
                WorkEvent::StorageProgress(done, total) => {
                    if !self.quit_after_work {
                        self.status = format!("Moving library · verified {done} of {total} files…");
                    }
                }
                WorkEvent::StorageFinished(count, warnings) => {
                    self.busy = false;
                    self.status = if count == 0 {
                        "Storage folder updated".into()
                    } else {
                        format!("Storage updated · {count} files available in Library and Recents")
                    };
                    if !warnings.is_empty() {
                        self.error = Some(format!(
                            "Storage switched successfully. Some originals were retained:\n{}",
                            warnings.join("\n")
                        ));
                    }
                    if std::mem::take(&mut self.quit_after_work) {
                        self.request_quit(ctx);
                    }
                }
                WorkEvent::Files(result) => {
                    self.file_operation_finished(ctx, result);
                    if std::mem::take(&mut self.quit_after_work) {
                        self.request_quit(ctx);
                    }
                }
                WorkEvent::TrashRestored(result) => {
                    self.trash_restored(*result);
                    if std::mem::take(&mut self.quit_after_work) {
                        self.request_quit(ctx);
                    }
                }
                WorkEvent::ClipboardImage(result) => {
                    self.busy = false;
                    match result {
                        Ok(image) => {
                            self.install_document(
                                Document {
                                    image: Arc::new(image),
                                    annotations: vec![],
                                    geometry: Default::default(),
                                },
                                None,
                            );
                            self.last_path = None;
                            self.draft_title = "Pasted image".into();
                            self.view = View::Editor;
                            self.status = "Image pasted · creating editable project…".into();
                            self.error = None;
                        }
                        Err(error) => self.error = Some(error),
                    }
                }
                WorkEvent::FileCopied(path, result) => {
                    self.busy = false;
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    match result {
                        Ok([width, height]) => {
                            self.error = None;
                            self.status =
                                format!("Copied to clipboard · {name} · {width} × {height} px");
                        }
                        Err(error) => {
                            self.status = "Copy failed".into();
                            self.error = Some(format!("Could not copy {name}: {error}"));
                        }
                    }
                    if std::mem::take(&mut self.quit_after_work) {
                        self.request_quit(ctx);
                    }
                }
                WorkEvent::Displays(result) => match result {
                    Ok(displays) => {
                        self.displays = displays;
                        // A disconnected, explicitly chosen monitor must not
                        // silently redirect the next shortcut to another screen.
                        if self.settings.display_id.is_none() || self.settings.capture_all_displays
                        {
                            self.settings.display_id = self
                                .displays
                                .iter()
                                .find(|d| d.is_primary)
                                .or(self.displays.first())
                                .map(|d| d.id);
                        }
                    }
                    Err(error) => self.error = Some(error),
                },
                WorkEvent::Captured(generation, captured_at, result) => {
                    if generation != self.generation {
                        continue;
                    }
                    let Some(return_hidden) = self.pending_capture.take() else {
                        continue;
                    };
                    self.capture_cancel = None;
                    match result {
                        Ok(capture_start::Snapshots {
                            mut frames,
                            unavailable,
                        }) if !frames.is_empty() => {
                            if self.settings.capture_mode == capture::CaptureMode::FullScreen
                                && frames.len() == 1
                                && unavailable == 0
                            {
                                self.save_captured_image(ctx, frames.remove(0).image, captured_at);
                                continue;
                            }
                            let mut session = SelectionSession::new(
                                ctx,
                                frames,
                                captured_at,
                                self.settings.capture_mode,
                                return_hidden,
                            );
                            if unavailable > 0 {
                                for screen in &mut session.screens {
                                    screen.missing_display = true;
                                }
                            }
                            self.selection = Some(session);
                        }
                        result => {
                            self.error = Some(
                                result
                                    .err()
                                    .unwrap_or_else(|| "No display is available.".into()),
                            );
                            if !self.capture_keeps_workspace() {
                                self.view = View::Capture;
                            }
                            self.show(ctx);
                        }
                    }
                }
                WorkEvent::WindowCaptured(generation, display, request, bounds, at, result) => {
                    if generation != self.generation {
                        continue;
                    }
                    let Some(return_hidden) = self.pending_capture.take() else {
                        continue;
                    };
                    self.capture_cancel = None;
                    match (result, request.scroll) {
                        (Ok(image), Some(plan)) => self.start_window_scroll(
                            ctx,
                            display,
                            request.id,
                            capture_session::WindowScrollArea {
                                crop: request.crop,
                                bounds,
                                return_hidden,
                                plan,
                            },
                            image,
                            at,
                        ),
                        (Ok(image), None) => self.save_captured_image(ctx, image, at),
                        (Err(error), _) => {
                            self.restore_window(ctx, false);
                            self.error = Some(error);
                            if !self.capture_keeps_workspace() {
                                self.view = View::Capture;
                            }
                        }
                    }
                }
                WorkEvent::ScrollSection(generation, stitcher, result, final_sample) => {
                    if generation != self.generation {
                        continue;
                    }
                    self.busy = false;
                    let mut finish = false;
                    let mut collect_final = false;
                    let failed = result.is_err();
                    let unchanged = matches!(result, Ok(false));
                    if let Some(session) = &mut self.scroll_session {
                        session.clear_pending_pan();
                        let restart_failed = session.settle_reset();
                        session.sync_direction(&stitcher);
                        match result {
                            Ok(true) => {
                                if !session.paused {
                                    session.message = session.guidance().into();
                                }
                                session.texture = None;
                                session.single_frame_warning = false;
                            }
                            Ok(false) => {
                                if !session.paused {
                                    session.message = if stitcher.panorama_off_axis() {
                                        match session.mode {
                                            ScrollMode::Horizontal => "Return to the same rows to continue. Your preview is safe.",
                                            ScrollMode::Grid(_) => "Return to the last matched view.",
                                            ScrollMode::Vertical => "Return to the same columns to continue. Your preview is safe.",
                                        }
                                    } else if stitcher.needs_overlap() && session.speed == crate::scroll_capture::ScrollSpeed::Fast {
                                        "No overlap. Choose Done or restart from this view."
                                    } else if stitcher.needs_overlap() {
                                        match session.mode {
                                            ScrollMode::Vertical => "Scroll back up a little. Matching will resume automatically.",
                                            ScrollMode::Horizontal => "Pan back a little. Matching will resume automatically.",
                                            ScrollMode::Grid(_) => "Back up slightly",
                                        }
                                    } else {
                                        session.guidance()
                                    }
                                    .into();
                                }
                            }
                            Err(error) => {
                                session.message = error;
                                session.paused = true;
                                if final_sample || session.is_automatic() {
                                    session.texture = None;
                                }
                                if restart_failed && !final_sample {
                                    session.message.push_str(if matches!(session.mode, ScrollMode::Grid(_)) {
                                        " Resume to restart from this view. Your previous panorama is still available."
                                    } else {
                                        " Resume to restart from this view, or choose Done to keep the earlier capture."
                                    });
                                }
                            }
                        }
                        session.stitcher = Some(*stitcher);
                        session.next_capture =
                            std::time::Instant::now() + session.sample_interval();
                        if failed
                            && session.finish_requested
                            && matches!(session.mode, ScrollMode::Grid(_))
                        {
                            session.finish_requested = false;
                            session
                                .message
                                .push_str(" Resume to retry or use the last matched area.");
                        } else if final_sample && failed {
                            session.finish_requested = false;
                            session.message.push_str(
                                " Resume to retry, or choose Done to keep the accepted sections.",
                            );
                        }
                        // Done may cancel a step after the wheel event but before
                        // the redraw. Sample that last view without sending input.
                        finish = session.grid_complete()
                            || (session.finish_requested
                                && (final_sample || (!unchanged && session.is_automatic())));
                        collect_final = session.finish_requested && !finish;
                    }
                    if finish {
                        self.finish_scroll_capture(ctx);
                    } else if collect_final {
                        self.capture_scroll_section(ctx);
                    }
                }
                WorkEvent::ProjectLibraryReady(result) => {
                    self.project_migration_finished(ctx, result)
                }
                WorkEvent::LegacyCapturesRetired(warnings) => {
                    self.busy = false;
                    if !warnings.is_empty() {
                        self.error = Some(format!(
                            "Projects are safe; some old captures were retained: {}",
                            warnings.join("\n")
                        ));
                    }
                    if std::mem::take(&mut self.quit_after_work) {
                        self.request_quit(ctx);
                    }
                }
                WorkEvent::ScrollReview(result) => {
                    self.busy = false;
                    match result {
                        Ok(review) => {
                            self.scroll_review = Some(review);
                            self.status = "Review the joins before saving".into();
                        }
                        Err(error) => {
                            self.finish_capture_output(ctx, Err(error));
                        }
                    }
                    self.restore_window(ctx, false);
                }
                WorkEvent::CaptureFinished(output) => self.finish_capture_output(ctx, output),
                WorkEvent::Album(event) => self.album_event(ctx, event),
                WorkEvent::MissingOpen(path) => {
                    self.busy = false;
                    self.opening_image = false;
                    self.open_transition.clear();
                    self.forget_missing_recent(&path);
                    if self.remaining_recents_after_trash.is_none() {
                        self.error = None;
                    }
                    self.status =
                        "That file is no longer on disk. Its missing entry was removed.".into();
                    self.open_next_recent_after_trash(ctx);
                    if std::mem::take(&mut self.quit_after_work) {
                        self.request_quit(ctx);
                    }
                }
                WorkEvent::PrintPrepared(result) => match result {
                    Ok(prepared) => self.print_ready = Some(prepared),
                    Err(error) => self.finish_print(ctx, Err(error)),
                },
                WorkEvent::Prepared(path, result) => {
                    self.busy = false;
                    self.opening_image = false;
                    match result {
                        Ok(prepared) => {
                            let followed_trash =
                                self.remaining_recents_after_trash.take().is_some();
                            let imported_snagit = path
                                .extension()
                                .is_some_and(|e| e.eq_ignore_ascii_case("snagx"));
                            self.remember_browse_direction(&path);
                            let warnings = prepared.warnings;
                            let project_path = is_project_path(&path).then(|| path.clone());
                            let previous = self.open_transition.take_loading();
                            self.install_document(prepared.document, project_path);
                            self.last_texture =
                                Some(self.source_textures.get(ctx, prepared.source));
                            if let Some(composition) = prepared.composition {
                                self.privacy_preview.seed(
                                    ctx,
                                    self.document.as_ref().unwrap(),
                                    prepared.max_side,
                                    composition,
                                );
                            }
                            self.open_transition
                                .start(previous, self.document.as_ref().unwrap());
                            self.remember_opened_recent(path.clone());
                            self.last_path = Some(path);
                            self.view = View::Editor;
                            self.status = if imported_snagit {
                                "Snagit project imported · original file unchanged"
                            } else {
                                "Image opened"
                            }
                            .into();
                            if !followed_trash {
                                self.error = None;
                            }
                            if !warnings.is_empty() {
                                self.file_dialog = Some(FileDialog::ImportNotes(warnings));
                            }
                        }
                        Err(error) => {
                            self.remaining_recents_after_trash = None;
                            self.open_transition.clear();
                            self.error = Some(error);
                            self.status = "Could not open the file".into();
                        }
                    }
                    if std::mem::take(&mut self.quit_after_work) {
                        self.request_quit(ctx);
                    }
                }
                #[cfg(test)]
                WorkEvent::Opened(path, _edit, result) => {
                    self.busy = false;
                    self.opening_image = false;
                    match result {
                        Ok(document) => {
                            let project_path = is_project_path(&path).then(|| path.clone());
                            self.install_document(document, project_path);
                            self.remember_opened_recent(path.clone());
                            self.last_path = Some(path);
                            self.view = View::Editor;
                            self.fit = true;
                            self.status = "Image opened".into();
                            self.error = None;
                        }
                        Err(error) => {
                            self.error = Some(error);
                            self.status = "Could not open the file".into();
                        }
                    }
                    if std::mem::take(&mut self.quit_after_work) {
                        self.request_quit(ctx);
                    }
                }
                WorkEvent::ProjectSaved(path, saved_state, result) => {
                    self.busy = false;
                    match result {
                        Ok(()) => {
                            self.albums.editing = None;
                            self.library.file_saved(&path);
                            self.history.mark_saved(&saved_state);
                            self.project_saved(&path);
                            self.error = None;
                            self.remember_recent(path.clone());
                            self.project_path = Some(path);
                            if !self.has_unsaved_edits() {
                                self.clear_recovery();
                            }
                            self.status =
                                "Saved automatically · original image and edits in one project"
                                    .into();
                            if let Some(action) = self.after_save.take() {
                                self.perform_action(ctx, action, false);
                            }
                        }
                        Err(error) => {
                            self.error = Some(error);
                            self.status =
                                "Project save failed • your edits are still in memory".into();
                            self.project_save_failed();
                            self.pending_action = self.after_save.take();
                        }
                    }
                    if std::mem::take(&mut self.quit_after_work) {
                        self.request_quit(ctx);
                    }
                }
                WorkEvent::Exported(path, format, result) => {
                    self.busy = false;
                    match result {
                        Ok(()) => {
                            self.status =
                                format!("{} copy saved to {}", format.label(), path.display());
                            self.settings.image_save = storage::ImageSavePreferences::from_options(
                                self.save_as_panel.options,
                            );
                            self.error = None;
                            self.persist_settings();
                        }
                        Err(error) => {
                            self.error = Some(error);
                            self.status = format!("Could not save {} copy", format.label());
                        }
                    }
                    if std::mem::take(&mut self.quit_after_work) {
                        self.request_quit(ctx);
                    }
                }
            }
        }
    }

    fn has_unsaved_capture(&self) -> bool {
        self.document.is_some() && self.project_path.is_none()
    }

    fn has_unsaved_edits(&self) -> bool {
        self.has_unsaved_capture()
            || self
                .document
                .as_ref()
                .is_some_and(|document| self.history.is_dirty(document))
    }

    fn can_replace_image(&mut self, ctx: &egui::Context, action: PendingAction) -> bool {
        self.finish_edit();
        if self.allow_discard {
            return true;
        }
        if self.has_unsaved_capture() || self.has_unsaved_edits() {
            if self.save_project(ctx, false) {
                self.after_save = Some(action);
                return false;
            }
            self.pending_action = Some(action);
            self.show(ctx);
            false
        } else {
            true
        }
    }

    fn request_quit(&mut self, ctx: &egui::Context) {
        if self.scroll_review.is_some() {
            self.show(ctx);
            self.status = "Finish reviewing your scroll capture before quitting.".into();
            return;
        }
        if self.steps.active() {
            self.steps.quit_when_done = true;
            self.steps.stop();
            ctx.request_repaint();
            return;
        }
        if !self.captures_awaiting_save.is_empty() {
            self.status =
                "Finish the current task to save your pending capture before quitting".into();
            self.show(ctx);
            return;
        }
        if self.focus_frame_reference(ctx) {
            return;
        }
        if self.screen_text.open {
            self.close_screen_text(ctx);
        }
        self.close_capture_launcher(ctx);
        if let Some(recording) = &mut self.recording {
            recording.focus(ctx);
            return;
        }
        if let Some(session) = &mut self.scroll_session {
            session.message = "Finish or cancel the scrolling capture before quitting.".into();
            session.focus(ctx);
            return;
        }
        self.save_as_panel.open = false;
        if self.busy {
            self.quit_after_work = true;
            self.status = "Finishing the current file operation before quitting…".into();
            return;
        }
        if !self.can_replace_image(ctx, PendingAction::Quit) {
            return;
        }
        #[cfg(target_os = "windows")]
        if !self.allow_windows_video_change() {
            return;
        }
        #[cfg(target_os = "macos")]
        if !video_session::prepare_to_quit() {
            return;
        }
        if let Some(cancel) = self.capture_cancel.take() {
            cancel.store(true, Ordering::Release);
        }
        if self.stop_recovery() {
            return;
        }
        self.quitting = true;
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    fn capture_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        use crate::capture_panel::{self, Action, Availability};
        let response = capture_panel::ui(
            ui,
            &mut self.settings,
            &mut self.shape,
            &self.displays,
            Availability {
                capture: !self.busy && !self.screen_text.open,
                background: self.desktop.is_some(),
                permission_needed: cfg!(target_os = "macos")
                    && !self.demo
                    && !capture::screen_capture_permission(),
                demo: self.demo,
            },
            Some(self.app_icon.id()),
        );
        if response.changed {
            self.persist_settings();
        }
        if self.capture_copy_retry.is_some() {
            ui.horizontal(|ui| {
                if appearance::action_button(ui, "Retry copy", Icon::Copy, !self.busy, true)
                    .clicked()
                {
                    self.retry_capture_copy(ctx);
                }
                if appearance::action_button(
                    ui,
                    "Open capture in Editor",
                    Icon::Edit,
                    !self.busy,
                    false,
                )
                .clicked()
                    && let Some(output) = self.capture_copy_retry.clone()
                {
                    self.open_captured_image(ctx, output);
                }
            });
        }
        match response.action {
            Some(Action::Capture) => self.begin_capture(ctx),
            Some(Action::EditHotkey) => self.open_capture_hotkey(ctx),
            Some(Action::Panel) => self.toggle_capture_launcher(ctx),
            Some(Action::RefreshDisplays) => self.refresh_displays(ctx),
            Some(Action::ChooseFolder) => self.choose_library_folder(),
            Some(Action::Library) => {
                self.view = View::Library;
                self.library.refresh();
            }
            Some(Action::Background) => self.hide(ctx),
            Some(Action::Permission) => {
                let granted = capture::request_screen_capture_permission();
                self.status = if granted { "Screen capture permission granted" } else {
                    "Enable Bediz in macOS Screen & System Audio Recording settings, then reopen if requested."
                }.into();
            }
            None => {}
        }
    }

    fn viewer_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    self.document.is_some(),
                    appearance::primary(ui.ctx(), "Edit & annotate"),
                )
                .clicked()
            {
                self.view = View::Editor;
            }
            if ui.button("Fit").clicked() {
                self.fit = true;
            }
            if ui.button("100%").clicked() {
                self.fit = false;
                self.zoom = 1.0;
            }
            if crate::appearance::zoom_slider(ui, &mut self.zoom, 0.1..=4.0).changed() {
                self.fit = false;
            }
            ui.weak(format!("{:.0}%", self.zoom * 100.));
        });
        let Some(image) = &self.last_image else {
            ui.add_space(50.0);
            ui.heading("View an image");
            ui.label("Open an existing image, or make your first capture.");
            return;
        };
        if self.last_texture.is_none() {
            self.last_texture = Some(load_texture(ctx, "viewer", image));
        }
        let output_size = self
            .document
            .as_ref()
            .map_or([image.width(), image.height()], Document::output_size);
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{} × {} pixels", output_size[0], output_size[1]));
            if let Some(path) = &self.last_path {
                ui.weak(path.display().to_string());
            }
        });
        if self.last_path.is_none() && !self.busy && ui.button("Retry saving capture").clicked() {
            self.save_project(ctx, false);
        }
        let size = Vec2::new(output_size[0] as f32, output_size[1] as f32);
        let available = ui.available_size() - Vec2::splat(14.0);
        if self.fit {
            self.zoom = (available.x / size.x)
                .min(available.y / size.y)
                .clamp(0.01, 1.0);
        }
        let pinch_offset = crate::canvas_zoom::prepare(
            ui,
            "viewer-canvas-scroll",
            &mut self.zoom,
            &mut self.fit,
            false,
            true,
        );
        let mut scroll = egui::ScrollArea::both().id_salt("viewer-canvas-scroll");
        if let Some(offset) = pinch_offset {
            scroll = scroll.scroll_offset(offset);
        }
        scroll
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, visible| {
                let (rect, _) = ui.allocate_exact_size(size * self.zoom, egui::Sense::hover());
                crate::canvas_zoom::remember(
                    ui,
                    "viewer-canvas-scroll",
                    rect,
                    Rect::from_min_size(rect.min + visible.min.to_vec2(), visible.size())
                        .intersect(ui.clip_rect()),
                    None,
                );
                let painter = ui.painter();
                crate::editor::paint_transparency_grid(painter, rect, rect.min, 16., [54, 69]);
                if let Some(texture) = &self.last_texture {
                    if let Some(document) = &self.document {
                        let painter = painter.with_clip_rect(rect.intersect(ui.clip_rect()));
                        if document.geometry.canvas.is_some()
                            || document.geometry.page.is_some()
                            || (document.geometry.has_cutouts()
                                || document.geometry.effects.active())
                            || document
                                .annotations
                                .iter()
                                .any(|a| a.visible() && a.kind.needs_composite())
                        {
                            match self.privacy_preview.texture(ctx, document) {
                                Ok(Some(processed)) => render::paint_document_image(
                                    &painter,
                                    processed.id(),
                                    document,
                                    rect,
                                ),
                                state => {
                                    painter.rect_filled(
                                        rect,
                                        0,
                                        appearance::palette(ui.ctx()).paper,
                                    );
                                    let message = match state {
                                        Err(error) => {
                                            format!("Privacy preview unavailable: {error}")
                                        }
                                        _ => "Updating privacy preview…".into(),
                                    };
                                    painter.text(
                                        rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        message,
                                        egui::FontId::proportional(14.0),
                                        appearance::palette(ui.ctx()).muted,
                                    );
                                }
                            }
                        } else {
                            self.privacy_preview.clear();
                            render::paint_document_image(&painter, texture.id(), document, rect);
                            render::paint_document_annotations(
                                &painter, document, rect.min, self.zoom,
                            );
                        }
                    } else {
                        painter.image(
                            texture.id(),
                            rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                }
            });
    }

    fn library_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let action = self.library.ui(ui, &self.settings.output_dir);
        self.sync_library_references();
        if let Some(action) = action {
            self.library_action(ctx, action);
        }
    }
    /// File name of the open project or image, if any.
    fn document_name(&self) -> Option<String> {
        self.document.as_ref()?;
        if self.albums.editing.is_some() {
            return Some(self.draft_title.clone());
        }
        Some(
            self.project_path
                .as_ref()
                .or(self.last_path.as_ref())
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| self.draft_title.clone()),
        )
    }

    /// Title and one-line summary of the current page, beside the navigation.
    fn page_title(&self, ui: &mut egui::Ui, view: View) {
        let name = self.document_name();
        let (title, summary) = match view {
            View::Home => ("Home".to_owned(), "Capture. Annotate. Make it clear."),
            View::Capture => ("Capture".to_owned(), "Set up here. Capture from anywhere."),
            View::Create => (
                "Create".to_owned(),
                "Start with a blank canvas or a template.",
            ),
            View::Albums => ("Albums".to_owned(), "Organize captures by project."),
            View::NewAlbum => ("New album".to_owned(), "Choose a layout for your captures."),
            View::Album => (
                self.albums.title().unwrap_or("Capture Album").to_owned(),
                "Capture album",
            ),
            View::Library => (
                "Your image library".to_owned(),
                if self.has_unsaved_edits() {
                    "Your current image has unsaved changes in Editor"
                } else {
                    "Every capture. Ready when you need it."
                },
            ),
            View::Viewer => (
                name.unwrap_or_else(|| "Editor".into()),
                "View only · Choose Editor to annotate",
            ),
            View::Editor => (
                name.unwrap_or_else(|| "Editor".into()),
                "Capture. Annotate. Make it clear.",
            ),
            View::VideoStart => ("Video".to_owned(), "MP4, MOV and Bediz video projects"),
            View::Video => (
                self.video_path
                    .as_ref()
                    .and_then(|path| path.file_name())
                    .map_or_else(
                        || "Video".into(),
                        |name| name.to_string_lossy().into_owned(),
                    ),
                if self.editing_video_frame() {
                    "Frame annotations"
                } else {
                    "Video"
                },
            ),
        };
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.;
            ui.add_space(3.);
            ui.add(egui::Label::new(egui::RichText::new(title).strong().size(15.)).truncate());
            ui.add(
                egui::Label::new(
                    egui::RichText::new(summary)
                        .size(11.5)
                        .color(appearance::palette(ui.ctx()).muted),
                )
                .truncate(),
            );
        });
    }

    /// The workspace allocates these controls from the right edge.
    fn document_menus(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, view: View) {
        let has_doc = self.document.is_some();
        let file = appearance::document_icon_button(ui, "File", Icon::Open)
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        egui::Popup::menu(&file)
            .align(egui::emath::RectAlign::BOTTOM_END)
            .gap(4.)
            .show(|ui| {
                ui.set_width(210.);
                let shortcut = |key, modifiers| {
                    ctx.format_shortcut(&egui::KeyboardShortcut::new(modifiers, key))
                };
                let command = egui::Modifiers::COMMAND;
                if app_menu::row(ui, "Open…", Icon::Open, true, "")
                    .hover_hint("Open an image or editable project")
                    .clicked()
                {
                    ui.close();
                    self.open_image(ctx);
                }
                if app_menu::row(ui, "Open Project…", Icon::OpenProject, true, "").clicked() {
                    ui.close();
                    self.open_project(ctx);
                }
                if app_menu::row(ui, "Open Video…", Icon::Video, true, "").clicked() {
                    ui.close();
                    self.open_video(ctx);
                }
                ui.separator();
                if view == View::Video {
                    #[cfg(target_os = "macos")]
                    if app_menu::row(
                        ui,
                        "Save Video Project…",
                        Icon::Save,
                        true,
                        &shortcut(egui::Key::S, command),
                    )
                    .clicked()
                    {
                        ui.close();
                        video_session::save_project();
                    }
                    #[cfg(target_os = "windows")]
                    if app_menu::row(
                        ui,
                        "Save Video Project…",
                        Icon::Save,
                        true,
                        &shortcut(egui::Key::S, command),
                    )
                    .clicked()
                    {
                        ui.close();
                        self.save_windows_video();
                    }
                    return;
                }
                if app_menu::row(
                    ui,
                    "Save Project",
                    Icon::Save,
                    has_doc,
                    &shortcut(egui::Key::S, command),
                )
                .clicked()
                {
                    ui.close();
                    self.save_project(ctx, false);
                }
                if app_menu::row(
                    ui,
                    "Save As…",
                    Icon::SaveAs,
                    has_doc,
                    &shortcut(egui::Key::S, command | egui::Modifiers::SHIFT),
                )
                .clicked()
                {
                    ui.close();
                    self.begin_save_as();
                }
                ui.separator();
                if app_menu::row(
                    ui,
                    "Print…",
                    Icon::Print,
                    has_doc,
                    &shortcut(egui::Key::P, command),
                )
                .clicked()
                {
                    ui.close();
                    self.begin_print(ctx);
                }
            });

        if view == View::Editor {
            let image = appearance::toolbar_action_button(ui, "Image", Icon::View, has_doc, false)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .hover_hint("Resize, extend canvas, rotate, flip and crop");
            egui::Popup::menu(&image)
                .align(egui::emath::RectAlign::BOTTOM_END)
                .gap(4.)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    if let Some(document) = &mut self.document {
                        self.editor.image_menu(ui, document, &mut self.history);
                    }
                });
        }
    }

    /// Open a dropped file; show where it will land.
    fn dropped_files(&mut self, ctx: &egui::Context) {
        const TYPES: [&str; 13] = [
            "myimage",
            "snagx",
            "png",
            "jpg",
            "jpeg",
            "webp",
            "bmp",
            "tif",
            "tiff",
            "gif",
            "heif",
            "heic",
            crate::album::EXTENSION,
        ];
        let ready = !self.busy
            && !self.editing_video_frame()
            && self.workspace_unobscured()
            && !self.editor.has_modal();
        let (hovering, dropped) = ctx.input(|input| {
            (
                !input.raw.hovered_files.is_empty(),
                input
                    .raw
                    .dropped_files
                    .iter()
                    .find_map(|file| file.path.clone()),
            )
        });
        if hovering && ready {
            let rect = ctx.content_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("drop-target"),
            ));
            let p = appearance::palette(ctx);
            painter.rect_filled(rect, 0, p.navy.gamma_multiply(0.55));
            painter.rect_stroke(
                rect.shrink(14.),
                16,
                egui::Stroke::new(2_f32, p.ginger),
                egui::StrokeKind::Inside,
            );
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                format!("Drop to open in {}", crate::branding::NAME),
                egui::FontId::proportional(24.),
                Color32::WHITE,
            );
        }
        let Some(path) = dropped else {
            return;
        };
        if !ready {
            return;
        }
        if video_session::is_video_path(&path) {
            self.open_video_path(ctx, path);
            return;
        }
        let supported = path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| TYPES.contains(&extension.to_ascii_lowercase().as_str()));
        if supported {
            self.open_path(ctx, path, true);
        } else {
            self.status = format!("{} can’t open that kind of file.", crate::branding::NAME);
        }
    }

    fn workspace_unobscured(&self) -> bool {
        self.scroll_review.is_none()
            && self.library.organizer.is_none()
            && !self.discovery.open
            && !self.commands.open
            && !self.steps.setup
            && !self.steps.active()
            && self.capture_hotkey_editor.is_none()
            && !self.guide_open
            && !self.help.open
            && !self.about_open
            && !self.updates.open
            && !self.appearance_open
            && !self.recovery.prompt
            && self.pending_action.is_none()
            && self.file_dialog.is_none()
            && !self.save_as_panel.open
    }

    /// Input locks for background work preserve the whole workspace's colors.
    /// A visible app/editor dialog still supplies its usual dimmed backdrop.
    fn workspace_has_dialog(&self) -> bool {
        !self.workspace_unobscured() || self.editor.has_dialog()
    }

    fn editing_video_frame(&self) -> bool {
        #[cfg(target_os = "windows")]
        if self.windows_timeline.opening_frame() {
            return true;
        }
        self.frame_reference.is_some()
    }

    fn video_workspace_active(&self) -> bool {
        self.view == View::Video
    }

    fn workspace_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Keep navigation instant for short tab changes. Release inactive caches
        // without closing the current document or releasing its active texture.
        if matches!(
            self.view,
            View::Editor | View::Library | View::Albums | View::Album
        ) || self.busy
            || self.opening_image
        {
            self.browser_active = true;
            self.browser_idle_until = None;
        } else if std::mem::take(&mut self.browser_active) {
            self.browser_idle_until =
                Some(std::time::Instant::now() + std::time::Duration::from_secs(15));
        }
        if let Some(until) = self.browser_idle_until {
            let remaining = until.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                self.browser_idle_until = None;
                self.source_textures.clear();
                if let Some(loader) = &self.image_loader {
                    loader.clear();
                }
                self.library.trim_inactive();
            } else {
                ctx.request_repaint_after(remaining);
            }
        }
        if self.view != View::Library {
            self.library.clear_desk_preview();
        }
        let unobscured = self.workspace_unobscured();
        let animate_canvas = self.view == View::Editor
            && self.document.is_some()
            && unobscured
            && !self.editor.has_modal();
        if !animate_canvas {
            self.open_transition.clear();
        }
        let paint_start =
            (animate_canvas && self.opening_image).then(|| ui.painter().add(egui::Shape::Noop).0);
        appearance::input_scope(
            ui,
            !self.busy && unobscured,
            !self.workspace_has_dialog(),
            |ui| match self.view {
                View::Home => self.home_ui(ui, ctx),
                View::Capture => self.capture_ui(ui, ctx),
                View::Library => self.library_ui(ui, ctx),
                View::Viewer => self.viewer_ui(ui, ctx),
                View::Editor => self.editor_ui(ui, ctx),
                View::VideoStart => self.video_start_ui(ui, ctx),
                View::Video => {
                    if self.frame_reference.is_some() {
                        ui.push_id("video-frame-editor", |ui| self.frame_reference_ui(ui, ctx));
                        return;
                    }
                    #[cfg(target_os = "windows")]
                    self.windows_timeline_ui(ui, ctx);
                    #[cfg(target_os = "macos")]
                    {
                        self.video_bounds = Some(ui.available_rect_before_wrap());
                    }
                }
                View::Create => {
                    if let Some(spec) = self.create_panel.ui(ui) {
                        self.create_image(ctx, spec);
                    }
                }
                View::Albums => self.album_manager_ui(ui, ctx),
                View::NewAlbum => self.new_album_ui(ui, ctx),
                View::Album => self.album_workspace_ui(ui, ctx),
            },
        );
        if let Some(size) = self.library.settled_thumbnail_size(ctx)
            && self.settings.library.tile_size != size
        {
            self.settings.library.tile_size = size;
            self.persist_settings();
        }
        if animate_canvas
            && let Some(viewport) = crate::canvas_zoom::viewport(ctx, "annotation-canvas-scroll")
        {
            if let Some(start) = paint_start {
                self.open_transition.capture_loading(ui, start, viewport);
            } else if !self.busy && !self.editor.has_modal() {
                self.open_transition
                    .paint(ui, viewport, self.document.as_ref().unwrap());
            } else {
                self.open_transition.clear();
            }
        }
    }

    fn editor_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if let Some(target) = &self.albums.editing
            && appearance::action_button(ui, "Return to album", Icon::Back, true, false).clicked()
        {
            self.open_path(ctx, target.path.clone(), true);
        }
        if self.document.is_none() && ui.is_enabled() && !self.busy {
            let paste = ui.input_mut(|i| {
                let paste = i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)));
                i.events.retain(|e| !matches!(e, egui::Event::Paste(_)));
                paste
            });
            if paste {
                self.paste_new_image(ctx);
            }
        }
        let Some(document) = &mut self.document else {
            if self.busy {
                ui.centered_and_justified(|ui| ui.weak(self.status.as_str()));
                return;
            }
            // An empty editor offers the ways to fill it instead of a line of text.
            let mut chosen = None;
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() * 0.28).max(12.));
                let (badge, _) = ui.allocate_exact_size(egui::vec2(56., 56.), egui::Sense::hover());
                ui.painter()
                    .rect_filled(badge, 14, appearance::palette(ui.ctx()).cream);
                appearance::icon(
                    ui.painter(),
                    badge.center(),
                    Icon::Edit,
                    appearance::palette(ui.ctx()).accent,
                    28.,
                );
                ui.add_space(6.);
                ui.label(egui::RichText::new("Nothing open yet").size(20.).strong());
                ui.label(
                    egui::RichText::new(
                        "Drop an image here, pick one from Recents, or start below.",
                    )
                    .color(appearance::palette(ui.ctx()).muted),
                );
                ui.add_space(8.);
                ui.allocate_ui_with_layout(
                    egui::vec2(330., 30.),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        for (index, (label, icon)) in [
                            ("Open image…", Icon::Open),
                            ("Capture", Icon::Capture),
                            ("Paste image", Icon::Copy),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            if appearance::action_button(ui, label, icon, true, index == 0)
                                .clicked()
                            {
                                chosen = Some(index);
                            }
                        }
                    },
                );
            });
            match chosen {
                Some(0) => self.open_image(ctx),
                Some(1) => self.view = View::Capture,
                Some(2) => self.paste_new_image(ctx),
                _ => {}
            }
            return;
        };
        if self.last_texture.is_none() {
            self.last_texture = Some(load_texture(ctx, "editor", &document.image));
        }
        self.editor.workspace_tools(
            ui,
            document,
            &mut self.history,
            self.settings.editor_dock,
            self.settings.editor_dock_position,
        );
        self.editor.ui(
            ui,
            document,
            &mut self.history,
            self.last_texture.as_ref().unwrap(),
            &mut self.privacy_preview,
        );
        self.settings.editor_dock_position = self.editor.dock_position();
        if let Some(mode) = self.editor.take_dock_mode_change() {
            self.settings.editor_dock = mode;
        }
    }
}

impl eframe::App for MyImageApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // The resident launcher's transparent viewport needs true alpha around
        // its rounded shell. Other windows paint their opaque panel surfaces.
        [0.; 4]
    }
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        crate::image_clipboard::complete_paste_input(ctx, input);
    }
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.video_bounds = None;
        self.update_workspace(ctx, frame);
        #[cfg(all(target_os = "macos", debug_assertions))]
        if self.demo && capture_buffer_test::output_dir().is_some() {
            capture_buffer_test::advance(self, ctx);
        }
        let peeking = self.library.finish_peek(ctx);
        if self.video_path.is_some() {
            let obstructed = peeking
                || !self.workspace_unobscured()
                || egui::Popup::is_any_open(ctx)
                || ctx.memory(|memory| memory.top_modal_layer().is_some())
                || ctx.input(|input| !input.raw.hovered_files.is_empty());
            let bounds = self.video_bounds.filter(|_| !obstructed);
            #[cfg(target_os = "macos")]
            video_session::layout(
                frame,
                ctx,
                bounds,
                self.video_bounds.is_none(),
                self.library.over_thumbnail(),
            );
            #[cfg(target_os = "windows")]
            self.layout_windows_video(ctx, frame, bounds);
        }
    }
}

impl MyImageApp {
    fn workspace_panels(&mut self, ctx: &egui::Context) {
        self.trash_shortcut(ctx);
        self.library
            .begin_peek(ctx, !self.busy && !self.workspace_has_dialog());
        let previous_view = self.view;
        self.workspace_header(ctx);
        if previous_view != self.view {
            self.finish_edit();
            if self.view == View::Library {
                self.library.refresh();
            }
        }
        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::NONE
                    .fill(crate::appearance::surface(ctx))
                    .inner_margin(egui::Margin::symmetric(10, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.busy {
                        ui.spinner();
                    }
                    if self.capture_requested {
                        ui.weak("Capture queued").hover_hint("Capture starts when the current file operation finishes.");
                    }
                    if self.undo_trash.is_none() && self.view == View::Editor
                        && let Some(name) = self.document_name()
                    {
                        ui.spacing_mut().item_spacing.x = 6.;
                        ui.add(
                            egui::Label::new(egui::RichText::new(name).size(12.5).strong())
                                .truncate(),
                        )
                        .hover_hint("The open project");
                        ui.label(
                            egui::RichText::new(if self.has_unsaved_edits() {
                                "· Unsaved changes ·"
                            } else if self.project_path.is_some() {
                                "· Saved ·"
                            } else {
                                "·"
                            })
                            .size(12.5)
                            .color(appearance::palette(ui.ctx()).muted),
                        );
                    }
                    let show_undo = self.can_undo_album_move();
                    if self.undo_trash.is_none() && !show_undo {
                        ui.label(
                            egui::RichText::new(&self.status)
                                .size(12.5)
                                .color(appearance::palette(ui.ctx()).muted),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let menu = ui
                            .scope(|ui| {
                                ui.spacing_mut().button_padding = egui::vec2(4., 3.);
                                egui::containers::menu::MenuButton::from_button(
                                    egui::Button::image(
                                        egui::Image::new((self.app_icon.id(), egui::vec2(28., 28.)))
                                            .alt_text("App menu"),
                                    )
                                    .min_size(egui::vec2(36., 34.))
                                    .corner_radius(9),
                                )
                                .config(app_menu::config(ctx))
                                .ui(ui, |ui| self.app_menu_contents(ui, ctx))
                            })
                            .inner;
                        menu.0.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                ui.is_enabled(),
                                "App menu",
                            )
                        });
                        let badge = self.updates.notification(&self.settings.updates).is_some();
                        if badge || self.updates.pending_notes {
                            let palette = appearance::palette(ctx);
                            let center = menu.0.rect.right_top() + Vec2::new(-4., 4.);
                            ui.painter().circle(center, 5., palette.accent, Stroke::new(1.5_f32, palette.surface));
                        }
                        menu.0.hover_hint(if badge { "App menu · Update available" } else if self.updates.pending_notes { "App menu · What's New" } else { "App menu" });
                        if let Some(warning) = &self.recovery.warning {
                            ui.colored_label(appearance::palette(ui.ctx()).ginger, "Autosave needs attention").hover_hint(warning);
                        } else if self.recovery.writing {
                            ui.weak("Autosaving…");
                        } else if let Some(time) = &self.recovery.saved_at {
                            ui.weak(format!("Autosaved {time}")).hover_hint("Recovery copy saved. Use Save project for your permanent editable file.");
                        }
                        if self.undo_trash.is_some() {
                            self.trash_status(ui);
                        } else if show_undo {
                            self.album_move_status(ui);
                        }
                    });
                });
            });
        self.recents_panel(ctx);

        let previous_dock = (
            self.settings.editor_dock,
            self.settings.editor_dock_position,
        );
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).fill(appearance::workspace_fill(ctx)))
            .show(ctx, |ui| {
                appearance::top_shade(ui);
                if let Some(error) = &self.error {
                    dialogs::notice(
                        ui,
                        DialogIcon::Info,
                        &format!("{} needs attention", crate::branding::NAME),
                        error,
                        true,
                    );
                    if dialogs::secondary(ui, "Dismiss message", DialogIcon::Close).clicked() {
                        self.error = None;
                    }
                }
                if let Some((message, any_registered)) = self
                    .desktop
                    .as_ref()
                    .and_then(DesktopIntegration::hotkey_warning)
                    .map(|(message, any_registered)| (message.to_owned(), any_registered))
                {
                    dialogs::notice(
                        ui,
                        DialogIcon::Capture,
                        if any_registered {
                            "Some capture shortcuts are unavailable"
                        } else {
                            "Capture shortcuts unavailable"
                        },
                        &message,
                        !any_registered,
                    );
                    ui.horizontal_wrapped(|ui| {
                        if dialogs::secondary(ui, "Retry shortcuts", DialogIcon::Refresh).clicked()
                            && let Some(desktop) = &mut self.desktop
                        {
                            let _ = desktop.retry_hotkey();
                        }
                        if dialogs::secondary(ui, "Change shortcut", DialogIcon::Settings).clicked()
                        {
                            self.open_capture_hotkey(ctx);
                        }
                        if dialogs::secondary(ui, "Dismiss", DialogIcon::Close).clicked()
                            && let Some(desktop) = &mut self.desktop
                        {
                            desktop.dismiss_hotkey_warning();
                        }
                    });
                }
                self.workspace_ui(ui, ctx);
            });
        if let Some((pins, order)) = self.editor.take_toolbar_change() {
            self.settings.editor_toolbar = pins;
            self.settings.editor_tool_order = order;
            self.settings.toolbar_layout_version = self
                .settings
                .toolbar_layout_version
                .max(crate::editor::TOOLBAR_LAYOUT_VERSION);
            self.persist_settings();
        } else if previous_dock
            != (
                self.settings.editor_dock,
                self.settings.editor_dock_position,
            )
        {
            self.persist_settings();
        }
    }

    fn update_workspace(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.expire_trash_undo(ctx);
        self.calico.cancel_on_escape(ctx);
        if self.restore_frames_left > 0 {
            self.apply_window_restoration(ctx);
        } else {
            // Record normal geometry before the first --background hide and
            // before processing a hotkey that replaces this window with capture.
            self.remember_window(ctx);
        }
        if !self.initialized {
            self.initialized = true;
            self.start_recovery(ctx);
            self.start_project_migration(ctx);
            #[cfg(target_os = "macos")]
            match crate::desktop::TerminationGuard::install(ctx.clone(), self.desktop_tx.clone()) {
                Ok(guard) => self._termination_guard = Some(guard),
                Err(error) => {
                    self.error = Some(format!("Native quit protection unavailable: {error}"))
                }
            }
            #[cfg(target_os = "macos")]
            match crate::desktop::ApplicationMenu::install(ctx.clone(), self.desktop_tx.clone()) {
                Ok(menu) => self.application_menu = Some(menu),
                Err(error) => self.error = Some(format!("Application menu unavailable: {error}")),
            }
            match DesktopIntegration::new(
                ctx.clone(),
                self.desktop_tx.clone(),
                self.settings.capture_shortcut.clone(),
                !self.demo,
            ) {
                Ok(desktop) => self.desktop = Some(desktop),
                Err(error) => {
                    self.error = Some(format!("Background integration unavailable: {error}"))
                }
            }
            self.refresh_displays(ctx);
            if self.background_start && self.desktop.is_some() {
                self.hide(ctx);
            }
        }
        self.handle_events(ctx);
        if self.steps.active() {
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.steps.stop();
            }
            self.step_ui(ctx);
            return;
        }
        self.resume_capture_requests(ctx);
        self.poll_external_open(ctx);
        let recording_active = self.recording_active();
        if let Some(desktop) = &mut self.desktop {
            desktop.set_capture_active(
                self.pending_capture.is_some()
                    || self.selection.is_some()
                    || self.scroll_session.is_some()
                    || recording_active,
            );
            desktop.set_scroll_controls_active(
                self.scroll_session
                    .as_ref()
                    .is_some_and(ScrollSession::uses_scroll_shortcuts),
            );
        }
        self.poll_update_service(ctx, frame);
        #[cfg(target_os = "macos")]
        if let Some(menu) = &self.application_menu {
            menu.set_information_enabled(self.can_open_information());
        }
        self.poll_print(ctx, frame);
        self.promote_edited_recent(ctx);
        self.autosave_project(ctx);
        self.autosave(ctx);
        if let Some(desktop) = &mut self.desktop {
            desktop.update_capture_menu(
                crate::capture_panel::menu_summary(&self.settings, self.shape, &self.displays),
                !self.quitting && !self.quit_after_work,
            );
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            if let Some(session) = &mut self.scroll_session {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                session.message =
                    "Choose Done to keep this capture or Cancel to discard it.".into();
            } else if self.selection.is_some() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.cancel_selection(ctx);
            } else if self.desktop.is_some() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.hide(ctx);
            } else {
                self.request_quit(ctx);
                if !self.quitting {
                    ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                }
            }
        }
        if !self.quitting {
            self.capture_launcher_ui(ctx);
            self.screen_text_ui(ctx);
        }
        if self.quitting {
            return;
        }
        // Dedicated overlays advance while the editor remains hidden. If an
        // overlay closes and shows the editor, paint it in this same frame so
        // the post-paint reveal never exposes an empty editor surface.
        if self.selection.is_some() {
            self.selection_ui(ctx);
            if self.selection.is_some() {
                return;
            }
        }
        if self.recording.is_some() {
            self.recording_ui(ctx);
            if self.recording.is_some() {
                return;
            }
        }
        if self.scroll_session.is_some() {
            self.scroll_session_ui(ctx);
            if self.scroll_session.is_some() {
                return;
            }
        }
        if self.hidden.load(Ordering::Relaxed) {
            return;
        }
        if !self.about_open
            && !self.updates.open
            && self.can_open_information()
            && self.workspace_unobscured()
            && !egui::Popup::is_any_open(ctx)
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::F1))
        {
            self.help_for_view(ctx);
        }
        self.command_input(ctx);
        self.prepare_updates(ctx);
        if self.video_workspace_active()
            && !self.editing_video_frame()
            && self.workspace_unobscured()
            && ctx.input_mut(|input| {
                input.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::S,
                ))
            })
        {
            #[cfg(target_os = "macos")]
            video_session::save_project();
            #[cfg(target_os = "windows")]
            self.save_windows_video();
        }
        if !self.busy
            && self.workspace_unobscured()
            && !self.video_workspace_active()
            && self.capture_hotkey_editor.is_none()
            && !self.guide_open
            && !self.help.open
            && !self.about_open
            && !self.updates.open
            && !self.appearance_open
            && !self.recovery.prompt
            && self.pending_action.is_none()
            && self.file_dialog.is_none()
            && !self.save_as_panel.open
            && !self.editor.has_modal()
        {
            let save = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
            let save_as = egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                egui::Key::S,
            );
            if ctx.input_mut(|i| i.consume_shortcut(&save_as)) {
                self.begin_save_as();
            } else if ctx.input_mut(|i| i.consume_shortcut(&save)) {
                self.save_project(ctx, false);
            } else if ctx.input_mut(|i| {
                i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::P,
                ))
            }) {
                self.begin_print(ctx);
            }
        }
        self.dropped_files(ctx);
        self.workspace_panels(ctx);
        self.commands_ui(ctx);
        self.discovery_ui(ctx);
        self.scroll_review_ui(ctx);
        self.step_setup_ui(ctx);
        self.album_move_shortcut(ctx);
        if let Some(document) = &self.document {
            let has_privacy = document
                .annotations
                .iter()
                .any(|a| a.visible() && a.kind.is_effect());
            if self.save_as_panel.show(ctx, document, has_privacy) {
                match self.save_as_panel.format {
                    SaveFormat::Project => {
                        self.save_as_panel.open = false;
                        if !self.save_project(ctx, true) {
                            self.save_as_panel.open = true;
                        }
                    }
                    SaveFormat::Image(format) => {
                        self.save_as_panel.options.format = format;
                        self.save_image_copy(ctx);
                    }
                }
            }
        }
        self.organizer_ui(ctx);
        self.file_dialog_ui(ctx);
        self.recovery_ui(ctx);
        self.about_ui(ctx, frame);
        self.help.show(ctx, &self.settings.capture_shortcut);
        self.updates_ui(ctx, frame);
        self.appearance_ui(ctx);
        self.capture_hotkey_ui(ctx);
        if self.recovery.ready
            && !self.recovery.prompt
            && self.pending_action.is_none()
            && self.file_dialog.is_none()
            && let Some(start) = crate::onboarding::show(
                ctx,
                &mut self.guide_open,
                &self.app_icon,
                &self.settings.capture_shortcut,
            )
        {
            use crate::onboarding::Start;
            self.settings.guide_version = crate::onboarding::VERSION;
            self.persist_settings();
            match start {
                Start::Dismiss => {}
                Start::Capture => {
                    self.finish_edit();
                    self.show_image_capture();
                }
                Start::Record => {
                    self.finish_edit();
                    self.show_video_capture();
                }
                Start::Create => {
                    self.finish_edit();
                    self.view = View::Create;
                }
                Start::Help => self.open_help(ctx),
            }
        }
        if self.workspace_unobscured() && !self.editor.has_modal() {
            self.calico.paint(ctx);
        } else {
            self.calico.stop();
        }
        if let Some(action) = self.pending_action.clone() {
            let prompt = Dialog::new("Save your changes?", "Keep your work ready for next time.", DialogIcon::Save, 470.).modal(ctx, egui::Id::new("unsaved_document"), |ui| {
                ui.label(
                    "Save an editable project to keep the original image, image edits, and every annotation.",
                );
                if self.has_unsaved_capture() {
                    ui.label("This image has no saved copy yet.");
                }
                dialogs::actions(ui, |ui| {
                    if dialogs::secondary(ui, "Keep editing", DialogIcon::Back).clicked() {
                        self.pending_action = None;
                    }
                    if dialogs::danger(ui, "Discard changes", DialogIcon::Trash).clicked() {
                        self.pending_action = None;
                        self.perform_action(ctx, action.clone(), true);
                    }
                    if dialogs::primary(ui, "Save and continue", DialogIcon::Save).clicked()
                        && self.save_project(ctx, false)
                    {
                        self.pending_action = None;
                        self.after_save = Some(action);
                    }
                });
            });
            if prompt.should_close() {
                self.pending_action = None;
            }
        }
        if !ctx.input(|input| input.pointer.any_down())
            && let Some(preferences) = self.editor.take_tool_preferences_change()
        {
            self.settings.editor_tools = preferences;
            self.persist_settings();
        }
        if !ctx.input(|input| input.pointer.any_down())
            && let Some(preferences) = self.editor.take_inspector_preferences_change()
        {
            self.settings.editor_inspector = preferences;
            self.persist_settings();
        }
        self.promote_edited_recent(ctx);
        self.autosave_project(ctx);
        self.autosave(ctx);
        crate::pointer_style::paint(ctx, self.settings.pointer_style);
    }
}

fn load_texture(ctx: &egui::Context, name: &str, image: &image::RgbaImage) -> egui::TextureHandle {
    // Keep the original pixels for cropping/saving, but never exceed the GPU's
    // texture limit when opening a large image or spanning a high-DPI display.
    let limit = ctx.input(|input| input.max_texture_side).max(1) as u32;
    let preview;
    let image = if image.width() > limit || image.height() > limit {
        let scale = limit as f64 / image.width().max(image.height()) as f64;
        preview = image::imageops::resize(
            image,
            (image.width() as f64 * scale).round().max(1.0) as u32,
            (image.height() as f64 * scale).round().max(1.0) as u32,
            image::imageops::FilterType::Triangle,
        );
        &preview
    } else {
        image
    };
    ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_unmultiplied(
            [image.width() as usize, image.height() as usize],
            image.as_raw(),
        ),
        egui::TextureOptions::LINEAR,
    )
}

fn demo_image() -> image::RgbaImage {
    image::RgbaImage::from_fn(1600, 1000, |x, y| {
        if x % 100 < 2 || y % 100 < 2 {
            image::Rgba([235, 240, 245, 255])
        } else {
            image::Rgba([
                (x * 180 / 1600 + 30) as u8,
                (y * 150 / 1000 + 35) as u8,
                125,
                255,
            ])
        }
    })
}

fn is_project_path(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("myimage"))
}

fn checked_save_path(mut path: PathBuf, extension: &str) -> Result<PathBuf, String> {
    if let Some(actual) = path.extension() {
        if !actual.eq_ignore_ascii_case(extension) {
            return Err(format!(
                "Please use a .{extension} filename for this file type."
            ));
        }
    } else {
        path.set_extension(extension);
        if path.exists() {
            return Err(format!(
                "{} already exists. Choose its full filename in the save dialog to confirm replacement.",
                path.display()
            ));
        }
    }
    Ok(path)
}

#[test]
fn native_reopen_keeps_the_current_workspace_until_open_editor_is_requested() {
    let ctx = egui::Context::default();
    let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
    app.guide_open = false;
    app.generation = 42;
    for view in [
        View::Library,
        View::Albums,
        View::Album,
        View::Video,
        View::Home,
    ] {
        app.view = view;
        for hidden in [false, true] {
            app.hidden.store(hidden, Ordering::Relaxed);
            app.desktop_tx.send(DesktopEvent::Reopen).unwrap();
            let output = ctx.run(egui::RawInput::default(), |ctx| app.handle_events(ctx));
            assert!(app.view == view);
            assert_eq!(app.generation, 42);
            assert!(!app.hidden.load(Ordering::Relaxed));
            let commands = &output.viewport_output[&egui::ViewportId::ROOT].commands;
            assert!(commands.contains(&ViewportCommand::Focus));
            assert!(commands.contains(&ViewportCommand::Visible(true)));
        }
    }

    app.view = View::Library;
    app.desktop_tx.send(DesktopEvent::Show).unwrap();
    let _ = ctx.run(egui::RawInput::default(), |ctx| app.handle_events(ctx));
    assert!(app.view == View::Editor);
}

#[cfg(test)]
mod video_workspace_tests {
    use super::*;

    #[test]
    fn video_start_hides_the_last_video_and_playback_hides_start_actions() {
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.guide_open = false;
        app.video_path = Some(PathBuf::from("previous.mp4"));
        for view in [View::VideoStart, View::Video] {
            app.view = view;
            app.video_bounds = None;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(840., 600.))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.workspace_ui(ui, ctx));
                },
            );
            for label in ["Record video", "Open video", "Open Capture panel"] {
                assert_eq!(
                    output.shapes.iter().any(|shape| matches!(
                        &shape.shape, egui::Shape::Text(text) if text.galley.job.text == label
                    )),
                    view == View::VideoStart,
                    "{label} visibility",
                );
            }
            assert_eq!(app.video_bounds.is_some(), view == View::Video);
        }
    }

    #[test]
    fn removing_the_open_recording_returns_to_video_start() {
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        let recording = PathBuf::from("removed.mp4");
        app.view = View::Video;
        app.video_path = Some(recording.clone());
        app.settings.recent_files.push(recording.clone());
        app.file_operation_finished(
            &ctx,
            crate::library_files::Outcome {
                missing: vec![recording.clone()],
                ..Default::default()
            },
        );
        assert!(app.view == View::VideoStart);
        assert!(!app.settings.recent_files.contains(&recording));
    }
}

#[cfg(test)]
mod loading_performance {
    use super::*;

    #[test]
    #[ignore = "manual opening performance measurement"]
    fn measure_opening_pipeline() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("capture.png");
        let pixels = image::RgbaImage::from_fn(3200, 2000, |x, y| {
            image::Rgba([(x % 251) as u8, (y % 241) as u8, ((x + y) % 239) as u8, 255])
        });
        pixels.save(&path).unwrap();
        let ctx = egui::Context::default();
        for side in [8192, 2048] {
            let _ = ctx.run(
                egui::RawInput {
                    max_texture_side: Some(side),
                    ..Default::default()
                },
                |_| {},
            );
            let start = std::time::Instant::now();
            let pixels = image::ImageReader::open(&path)
                .unwrap()
                .decode()
                .unwrap()
                .into_rgba8();
            let decoded = start.elapsed();
            let texture = load_texture(&ctx, "benchmark", &pixels);
            eprintln!(
                "opening baseline side={side}: decode={decoded:?}, UI texture preparation={:?}, total={:?}",
                start.elapsed() - decoded,
                start.elapsed()
            );
            let _ = std::hint::black_box(texture);
            let mut cache = crate::image_loading::LoadCache::default();
            let mut textures = crate::texture_cache::SourceTextures::default();
            for attempt in 0..3 {
                let start = std::time::Instant::now();
                let prepared = cache.open(&path, side as u32).unwrap();
                let background = start.elapsed();
                let texture = textures.get(&ctx, prepared.source);
                if !cfg!(debug_assertions) {
                    let limit = if attempt == 0 { 750 } else { 75 };
                    assert!(
                        start.elapsed() < std::time::Duration::from_millis(limit),
                        "Opening took {:?} on attempt {attempt}",
                        start.elapsed()
                    );
                }
                eprintln!(
                    "opening prepared side={side} attempt={attempt}: background={background:?}, UI enqueue={:?}, total={:?}",
                    start.elapsed() - background,
                    start.elapsed()
                );
                let _ = std::hint::black_box(texture);
            }
        }
    }
}

#[cfg(test)]
#[path = "showcase.rs"]
mod showcase;
