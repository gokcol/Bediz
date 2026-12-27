use super::*;
use image::ImageFormat;
use std::io::Cursor;
#[cfg(target_os = "macos")]
use std::sync::Mutex;

const MAX_ARTWORK: usize = 32 * 1024 * 1024;
pub(super) const PROJECT_TOO_LARGE: &str = "This edit would exceed the 128 MB video project limit. Remove a large image or use a shorter project.";
pub(super) const FRAME_UNAVAILABLE: &str =
    "The video timeline could not receive these annotations. Try again or cancel.";

#[derive(Clone, Copy)]
pub(super) struct Request {
    pub(super) id: u64,
    pub(super) time: i64,
    pub(super) available: i64,
    pub(super) editing: bool,
}

pub(super) struct Reference {
    request: Request,
    document: Document,
    history: EditHistory,
    editor: EditorState,
    texture: egui::TextureHandle,
    preview: PrivacyPreview,
    seconds: f64,
    error: Option<String>,
    sending: bool,
    confirm_cancel: bool,
}

#[cfg(target_os = "macos")]
pub(super) struct Artwork {
    bytes: Vec<u8>,
    composite: bool,
    objects: Option<Vec<u8>>,
}

#[cfg(target_os = "windows")]
pub(super) struct Artwork {
    pub(super) reference: super::windows_project::FrameReference,
    pub(super) annotations: Vec<document::Annotation>,
}

#[cfg(target_os = "macos")]
struct Bridge {
    ctx: egui::Context,
    tx: mpsc::Sender<WorkEvent>,
}

#[cfg(target_os = "macos")]
static BRIDGE: Mutex<Option<Bridge>> = Mutex::new(None);

#[cfg(target_os = "macos")]
type OpenReference = extern "C" fn(u64, *const u8, usize, i64, i64, *const u8, usize) -> bool;
#[cfg(target_os = "macos")]
type ApplyArtwork = extern "C" fn(*const u8, usize, *mut u8, usize, u32, u32) -> bool;

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn bediz_video_frame_bridge(open: OpenReference, apply: ApplyArtwork);
    fn bediz_video_frame_result(
        id: u64,
        bytes: *const u8,
        size: usize,
        duration: i64,
        kind: i32,
        objects: *const u8,
        objects_size: usize,
    ) -> i32;
}

#[cfg(target_os = "macos")]
pub(super) fn connect(ctx: &egui::Context, tx: mpsc::Sender<WorkEvent>) {
    if let Ok(mut bridge) = BRIDGE.lock() {
        *bridge = Some(Bridge {
            ctx: ctx.clone(),
            tx,
        });
    }
    // SAFETY: Registered on the main thread before opening the AppKit player.
    unsafe { bediz_video_frame_bridge(open_reference, apply_artwork) };
}

#[cfg(target_os = "macos")]
extern "C" fn open_reference(
    id: u64,
    bytes: *const u8,
    length: usize,
    time: i64,
    available: i64,
    objects: *const u8,
    objects_size: usize,
) -> bool {
    if bytes.is_null()
        || length == 0
        || length > MAX_ARTWORK
        || available <= 0
        || objects_size > MAX_ARTWORK
        || (objects_size > 0 && objects.is_null())
    {
        return false;
    }
    let Ok(bridge) = BRIDGE.lock() else {
        return false;
    };
    let Some(bridge) = bridge.as_ref() else {
        return false;
    };
    let tx = bridge.tx.clone();
    let ctx = bridge.ctx.clone();
    // SAFETY: Swift retains the PNG bytes for the duration of this callback.
    let png = unsafe { std::slice::from_raw_parts(bytes, length) }.to_vec();
    let objects = if objects_size == 0 {
        None
    } else {
        // SAFETY: The original object data is held by Swift during the same callback.
        Some(unsafe { std::slice::from_raw_parts(objects, objects_size) }.to_vec())
    };
    let request = Request {
        id,
        time,
        available,
        editing: objects.is_some(),
    };
    std::thread::spawn(move || {
        let result = decode_reference(&png, objects.as_deref());
        let _ = tx.send(WorkEvent::VideoFrameOpened(request, result));
        crate::runtime::wake_root(&ctx);
    });
    true
}

#[cfg(target_os = "macos")]
fn decode_reference(png: &[u8], objects: Option<&[u8]>) -> Result<Document, String> {
    let image = image::load_from_memory_with_format(png, ImageFormat::Png)
        .map(image::DynamicImage::into_rgba8)
        .map_err(|error| format!("Could not open the video frame: {error}"))?;
    let annotations = match objects {
        Some(objects) => serde_json::from_slice(objects)
            .map_err(|error| format!("Could not open the original annotations: {error}"))?,
        None => Vec::new(),
    };
    let document = Document {
        image: Arc::new(image),
        annotations,
        geometry: Default::default(),
    };
    document::validate_document(&document)?;
    Ok(document)
}

#[cfg(target_os = "macos")]
fn complete(request: Request, duration: i64, artwork: Option<&Artwork>) -> Result<(), String> {
    let (ptr, len, kind) = artwork.map_or((std::ptr::null(), 0, 0), |artwork| {
        (
            artwork.bytes.as_ptr(),
            artwork.bytes.len(),
            if artwork.composite { 2 } else { 1 },
        )
    });
    let (objects, size) = artwork
        .and_then(|a| a.objects.as_ref())
        .map_or((std::ptr::null(), 0), |bytes| (bytes.as_ptr(), bytes.len()));
    // SAFETY: Called from the main UI thread; Swift copies both buffers before returning.
    // The status corresponds to VideoFrameAcceptance in EditTimeline.swift.
    match unsafe { bediz_video_frame_result(request.id, ptr, len, duration, kind, objects, size) } {
        1 => Ok(()),
        -1 => Err(PROJECT_TOO_LARGE.into()),
        _ => Err(FRAME_UNAVAILABLE.into()),
    }
}

#[cfg(target_os = "macos")]
fn encode_artwork(mut document: Document, editing: bool) -> Result<Artwork, String> {
    if document.geometry != Default::default() {
        return Err("Frame annotations need the original video dimensions.".into());
    }
    if !editing
        && !document
            .annotations
            .iter()
            .any(document::Annotation::visible)
    {
        return Err("Add or show an annotation before sending it to the video.".into());
    }
    crate::document::validate_document(&document)?;
    let composite = document
        .annotations
        .iter()
        .any(|a| a.visible() && a.kind.needs_composite());
    let objects = serde_json::to_vec(&document.annotations).map_err(|error| error.to_string())?;
    let (bytes, objects) = if composite {
        (objects, None)
    } else {
        document.image = Arc::new(image::RgbaImage::new(
            document.image.width(),
            document.image.height(),
        ));
        let mut png = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(render::flatten(&document)?)
            .write_to(&mut png, ImageFormat::Png)
            .map_err(|error| error.to_string())?;
        (png.into_inner(), Some(objects))
    };
    if bytes.len() > MAX_ARTWORK
        || objects
            .as_ref()
            .is_some_and(|bytes| bytes.len() > MAX_ARTWORK)
    {
        return Err("This set of annotations exceeds the video artwork limit of 32 MB.".into());
    }
    Ok(Artwork {
        bytes,
        composite,
        objects,
    })
}

#[cfg(target_os = "macos")]
extern "C" fn apply_artwork(
    program: *const u8,
    program_len: usize,
    rgba: *mut u8,
    rgba_len: usize,
    width: u32,
    height: u32,
) -> bool {
    if program.is_null()
        || rgba.is_null()
        || program_len == 0
        || program_len > MAX_ARTWORK
        || width == 0
        || height == 0
        || width > 4096
        || height > 4096
        || rgba_len != width as usize * height as usize * 4
    {
        return false;
    }
    // SAFETY: Swift retains disjoint program and bitmap buffers during this callback.
    let program = unsafe { std::slice::from_raw_parts(program, program_len) };
    let rgba = unsafe { std::slice::from_raw_parts_mut(rgba, rgba_len) };
    let Ok(annotations) = serde_json::from_slice(program) else {
        return false;
    };
    let Some(image) = image::RgbaImage::from_raw(width, height, rgba.to_vec()) else {
        return false;
    };
    let document = Document {
        image: Arc::new(image),
        annotations,
        geometry: Default::default(),
    };
    let Ok(result) = render::flatten(&document) else {
        return false;
    };
    rgba.copy_from_slice(result.as_raw());
    true
}

#[cfg(target_os = "windows")]
pub(super) fn encode_artwork(document: Document, editing: bool) -> Result<Artwork, String> {
    if document.geometry != Default::default() {
        return Err("Frame annotations need the original video dimensions.".into());
    }
    if !editing
        && !document
            .annotations
            .iter()
            .any(document::Annotation::visible)
    {
        return Err("Add or show an annotation before sending it to the video.".into());
    }
    document::validate_document(&document)?;
    let mut png = Cursor::new(Vec::new());
    document
        .image
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    if png.get_ref().len() > MAX_ARTWORK {
        return Err("This frame exceeds the video artwork limit of 32 MB.".into());
    }
    Ok(Artwork {
        reference: super::windows_project::FrameReference::from_png(png.get_ref()),
        annotations: document.annotations,
    })
}

fn clock(time: i64) -> String {
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        time / 3_600_000,
        time / 60_000 % 60,
        time / 1_000 % 60,
        time % 1_000
    )
}

impl MyImageApp {
    fn complete_frame(
        &mut self,
        request: Request,
        duration: i64,
        artwork: Option<Artwork>,
    ) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        return complete(request, duration, artwork.as_ref());
        #[cfg(target_os = "windows")]
        self.complete_windows_frame(request, duration, artwork)
    }

    pub(super) fn open_frame_reference(
        &mut self,
        ctx: &egui::Context,
        request: Request,
        document: Result<Document, String>,
    ) {
        let document = match document {
            Ok(document) => document,
            Err(error) => {
                self.error = Some(error);
                let _ = self.complete_frame(request, 0, None);
                return;
            }
        };
        if self.frame_reference.is_some() || self.quitting {
            let _ = self.complete_frame(request, 0, None);
            return;
        }
        let texture = load_texture(ctx, "video-frame-reference", &document.image);
        let history = EditHistory::new(document.edit_state());
        let mut editor = EditorState::with_presets(storage::preset_library_path(self.demo));
        editor.set_tool_preferences(self.settings.editor_tools.clone());
        editor.set_toolbar(
            self.settings.editor_toolbar.clone(),
            self.settings.toolbar_layout_version,
        );
        editor.set_toolbar_order(self.settings.editor_tool_order.clone());
        editor.lock_reference();
        self.frame_reference = Some(Reference {
            request,
            document,
            history,
            editor,
            texture,
            preview: Default::default(),
            seconds: (if request.editing {
                request.available
            } else {
                request.available.min(3_000)
            }) as f64
                / 1_000.0,
            error: None,
            sending: false,
            confirm_cancel: false,
        });
        self.view = View::Video;
        self.show(ctx);
        ctx.request_repaint();
    }

    pub(super) fn frame_artwork_ready(
        &mut self,
        ctx: &egui::Context,
        request: Request,
        duration: i64,
        result: Result<Artwork, String>,
    ) {
        if self
            .frame_reference
            .as_ref()
            .is_none_or(|reference| reference.request.id != request.id)
        {
            return;
        }
        let error = match result
            .and_then(|artwork| self.complete_frame(request, duration, Some(artwork)))
        {
            Ok(()) => {
                self.frame_reference = None;
                ctx.request_repaint();
                return;
            }
            Err(error) => error,
        };
        if let Some(reference) = &mut self.frame_reference {
            reference.sending = false;
            reference.error = Some(error);
        }
    }

    pub(super) fn focus_frame_reference(&mut self, ctx: &egui::Context) -> bool {
        if self.frame_reference.is_some() {
            self.show(ctx);
            true
        } else {
            false
        }
    }

    pub(super) fn frame_reference_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(reference) = &mut self.frame_reference else {
            return;
        };
        let mut send = false;
        let mut cancel = false;
        let busy = reference.sending;
        let can_send = !busy && !reference.confirm_cancel && !reference.editor.has_modal();
        ui.horizontal(|ui| {
            let (icon, _) = ui.allocate_exact_size(egui::vec2(22., 22.), egui::Sense::hover());
            appearance::icon(
                ui.painter(),
                icon.center(),
                Icon::Video,
                appearance::palette(ui.ctx()).accent,
                16.,
            );
            ui.label(egui::RichText::new("Locked reference").strong());
            ui.monospace(clock(reference.request.time));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                send |= appearance::action_button(ui, "Send to Video", Icon::Check, can_send, true)
                    .clicked();
                if appearance::action_button(ui, "Cancel", Icon::Close, !busy, false).clicked() {
                    reference.confirm_cancel = true;
                }
                if reference.request.editing {
                    ui.monospace(clock(reference.request.available))
                        .hover_hint("Uses the layer's current timeline duration.");
                } else {
                    ui.add_enabled(
                        can_send,
                        egui::DragValue::new(&mut reference.seconds)
                            .range(0.001..=reference.request.available as f64 / 1000.0)
                            .speed(0.05)
                            .fixed_decimals(3)
                            .suffix(" s"),
                    )
                    .hover_hint("How long the annotations appear in the video");
                }
                ui.label("Duration");
            });
        });
        if let Some(error) = &reference.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        if busy {
            ui.weak("Preparing annotations…");
        }
        ui.separator();
        ui.add_enabled_ui(!busy && !reference.confirm_cancel, |ui| {
            reference.editor.workspace_tools(
                ui,
                &mut reference.document,
                &mut reference.history,
                self.settings.editor_dock,
                self.settings.editor_dock_position,
            );
            reference.editor.ui(
                ui,
                &mut reference.document,
                &mut reference.history,
                &reference.texture,
                &mut reference.preview,
            );
            self.settings.editor_dock_position = reference.editor.dock_position();
            if let Some(mode) = reference.editor.take_dock_mode_change() {
                self.settings.editor_dock = mode;
            }
            // The main editor persists toolbar preferences after this frame.
            self.editor.sync_frame_toolbar(&mut reference.editor);
        });
        if reference.confirm_cancel {
            let modal = crate::dialogs::Dialog::new(
                "Discard frame annotations?",
                "Keep editing to return to your annotations.",
                Icon::Edit,
                410.,
            )
            .modal(ui.ctx(), egui::Id::new("discard-frame-annotations"), |ui| {
                crate::dialogs::actions(ui, |ui| {
                    if crate::dialogs::secondary(ui, "Keep editing", Icon::Back).clicked() {
                        reference.confirm_cancel = false;
                    }
                    cancel |=
                        crate::dialogs::danger(ui, "Discard annotations", Icon::Trash).clicked();
                });
            });
            if modal.should_close() {
                reference.confirm_cancel = false;
            }
        }
        if cancel {
            let request = reference.request;
            let _ = self.complete_frame(request, 0, None);
            self.frame_reference = None;
            ctx.request_repaint();
        } else if send {
            reference
                .editor
                .finish_gesture(&mut reference.document, &mut reference.history);
            reference.sending = true;
            reference.error = None;
            let request = reference.request;
            let duration = if request.editing {
                request.available
            } else {
                ((reference.seconds * 1000.0).round() as i64).clamp(1, request.available)
            };
            let document = reference.document.clone();
            let tx = self.work_tx.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(WorkEvent::VideoFrameArtwork(
                    request,
                    duration,
                    encode_artwork(document, request.editing),
                ));
                crate::runtime::wake_root(&ctx);
            });
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn annotation(kind: &str) -> document::Annotation {
        serde_json::from_value(serde_json::json!({
            "kind": kind,
            "start": {"x": 4.0, "y": 2.0},
            "end": {"x": 18.0, "y": 12.0},
            "color": [240, 30, 45, 255],
            "stroke_width": 2.0,
            "fill": true,
            "text": "",
            "font_size": 12.0,
            "effect_size": 6
        }))
        .unwrap()
    }

    #[test]
    fn frame_handoff_rasterizes_only_artwork_and_preserves_original_pixels() {
        let background = Arc::new(RgbaImage::from_pixel(24, 24, Rgba([20, 120, 30, 255])));
        let objects = vec![annotation("Rectangle"), annotation("Arrow")];
        let doc = Document {
            image: background.clone(),
            annotations: objects.clone(),
            geometry: Default::default(),
        };
        let result = encode_artwork(doc, false).unwrap();
        assert!(!result.composite);
        let pixels = image::load_from_memory(&result.bytes).unwrap().to_rgba8();
        assert_eq!(pixels.dimensions(), background.dimensions());
        assert_eq!(pixels.get_pixel(22, 18).0[3], 0);
        assert_eq!(pixels.get_pixel(10, 6).0, [240, 30, 45, 255]);
        assert_eq!(background.get_pixel(10, 6).0, [20, 120, 30, 255]);
        let mut reference = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8((*background).clone())
            .write_to(&mut reference, ImageFormat::Png)
            .unwrap();
        let reopened = decode_reference(reference.get_ref(), result.objects.as_deref()).unwrap();
        assert_eq!(reopened.annotations, objects);
        assert_eq!(reopened.image, background);
    }

    #[test]
    fn sampling_tools_are_sent_as_commands_over_each_current_video_frame() {
        let reference = Arc::new(RgbaImage::from_pixel(24, 24, Rgba([255, 255, 255, 255])));
        let result = encode_artwork(
            Document {
                image: reference.clone(),
                annotations: vec![annotation("Pixelate")],
                geometry: Default::default(),
            },
            false,
        )
        .unwrap();
        assert!(result.composite);
        let mut current =
            RgbaImage::from_fn(24, 24, |x, y| Rgba([(x * 9) as u8, (y * 11) as u8, 0, 255]));
        let original = current.clone();
        let pixels = current.as_mut();
        assert!(apply_artwork(
            result.bytes.as_ptr(),
            result.bytes.len(),
            pixels.as_mut_ptr(),
            pixels.len(),
            24,
            24
        ));
        assert_eq!(current.get_pixel(20, 21), original.get_pixel(20, 21));
        assert_ne!(current.get_pixel(5, 4), original.get_pixel(5, 4));
        assert_ne!(current.get_pixel(5, 4), reference.get_pixel(5, 4));
    }
}
