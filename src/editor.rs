use crate::appearance::Icon as DialogIcon;
use crate::dialogs::{self, Dialog};
use crate::tooltip::TooltipExt as _;
use crate::{
    document::{Annotation, AnnotationKind, Document, EditHistory, EditState, Point},
    geometry::{CropRect, ImageGeometry},
    render,
};
#[path = "annotation_clipboard.rs"]
mod annotation_clipboard;
#[path = "annotation_layers.rs"]
mod annotation_layers;
#[path = "annotation_layout.rs"]
mod annotation_layout;
#[path = "annotation_presets.rs"]
mod annotation_presets;
#[path = "annotation_selection.rs"]
mod annotation_selection;
#[path = "area_selection.rs"]
mod area_selection;
#[path = "region_shape.rs"]
mod region_shape;
use region_shape::RegionShape;
#[path = "canvas_handles.rs"]
mod canvas_handles;
#[path = "canvas_menu.rs"]
mod canvas_menu;
#[path = "canvas_tools.rs"]
mod canvas_tools;
#[path = "object_canvas.rs"]
mod object_canvas;
use object_canvas::object_point;
#[path = "connector_tool.rs"]
mod connector_tool;
#[path = "editor_toolbar.rs"]
mod editor_toolbar;
pub(crate) use editor_toolbar::dock::Placement as DockPlacement;
#[path = "editor_tools.rs"]
mod editor_tools;
#[path = "fill_tool.rs"]
mod fill_tool;
#[path = "freehand.rs"]
mod freehand;
#[path = "image_effects_panel.rs"]
mod image_effects_panel;
#[path = "inspector_panel.rs"]
mod inspector_panel;
#[path = "inspector_widgets.rs"]
mod inspector_widgets;
#[path = "object_properties.rs"]
mod object_properties;
#[path = "page_correction_ui.rs"]
mod page_correction_ui;
#[path = "precision_tools.rs"]
mod precision_tools;
#[path = "privacy_scan_ui.rs"]
mod privacy_scan_ui;
#[path = "quick_styles.rs"]
mod quick_styles;
#[path = "region_scope.rs"]
mod region_scope;
#[path = "retouch_tools.rs"]
mod retouch_tools;
#[path = "rotation_ui.rs"]
mod rotation_ui;
#[path = "select_input.rs"]
mod select_input;
#[path = "selection_panel.rs"]
mod selection_panel;
#[path = "selection_size.rs"]
mod selection_size;
#[path = "shape_picker.rs"]
mod shape_picker;
#[path = "stamp_panel.rs"]
mod stamp_panel;
#[path = "text_editor.rs"]
mod text_editor;
#[path = "text_extract.rs"]
mod text_extract;
#[path = "text_path_ui.rs"]
mod text_path_ui;
#[path = "tool_appearance.rs"]
mod tool_appearance;
use annotation_selection::*;
use inspector_panel::Panel as InspectorPanel;
pub use inspector_panel::Preferences as InspectorPreferences;
pub use tool_appearance::ToolPreferences;

use eframe::egui::{
    self, Color32, CursorIcon, Key, Modifiers, PointerButton, Pos2, Rect, Sense, Stroke,
    StrokeKind, Vec2,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tool {
    #[default]
    Select,
    Area,
    Crop,
    CutOut,
    Wand,
    Magnify,
    Spotlight,
    Simplify,
    Text,
    Stamp,
    Fill,
    Arrow,
    Rectangle,
    Ellipse,
    Shape(AnnotationKind),
    Blur,
    Pixelate,
    Step,
    Callout,
    Highlighter,
    Pen,
    Eraser,
    StyleBrush,
    Measure,
    ColorInspector,
    Repair,
    ScreenshotText,
    Redact,
    ConnectedArrow,
}

fn shape_tool(kind: AnnotationKind) -> Tool {
    match kind {
        AnnotationKind::Rectangle => Tool::Rectangle,
        AnnotationKind::Ellipse => Tool::Ellipse,
        _ => Tool::Shape(kind),
    }
}

impl Tool {
    fn draws_annotation(self) -> bool {
        self.kind().is_some() && self != Self::Fill
    }

    fn places_on_click(self) -> bool {
        matches!(self, Self::Text | Self::Step | Self::Stamp)
    }

    fn kind(self) -> Option<AnnotationKind> {
        match self {
            Self::Select
            | Self::Area
            | Self::Crop
            | Self::CutOut
            | Self::Wand
            | Self::Eraser
            | Self::StyleBrush
            | Self::Measure
            | Self::ColorInspector
            | Self::Repair
            | Self::ScreenshotText
            | Self::Redact
            | Self::ConnectedArrow => None,
            Self::Magnify => Some(AnnotationKind::Magnify),
            Self::Spotlight => Some(AnnotationKind::Spotlight),
            Self::Simplify => Some(AnnotationKind::Simplify),
            Self::Fill => Some(AnnotationKind::Fill),
            Self::Stamp => Some(AnnotationKind::Stamp),
            Self::Text => Some(AnnotationKind::Text),
            Self::Arrow => Some(AnnotationKind::Arrow),
            Self::Rectangle => Some(AnnotationKind::Rectangle),
            Self::Ellipse => Some(AnnotationKind::Ellipse),
            Self::Shape(kind) => Some(kind),
            Self::Blur => Some(AnnotationKind::Blur),
            Self::Pixelate => Some(AnnotationKind::Pixelate),
            Self::Step => Some(AnnotationKind::Step),
            Self::Callout => Some(AnnotationKind::Callout),
            Self::Highlighter => Some(AnnotationKind::Highlighter),
            Self::Pen => Some(AnnotationKind::Freehand),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Handle {
    ArrowStart,
    ArrowEnd,
    ArrowBend,
    ArrowCurvePoint(usize),
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Left,
    Right,
    Top,
    Bottom,
    TextSize,
    CalloutTail,
    MagnifySource,
}

// On-curve adjustment handles, between the endpoints and the center bend handle.
const ARROW_CURVE_PARAMETERS: [f32; 2] = [0.25, 0.75];

enum GestureKind {
    Draw(usize),
    Move(usize),
    MoveMany(Vec<usize>),
    ResizeMany(Vec<usize>, Handle),
    Marquee { current: Point, initial: Vec<usize> },
    Resize(usize, Handle),
    Erase { last: Point },
}

struct Gesture {
    kind: GestureKind,
    before: EditState,
    origin: Point,
    preview_geometry: Option<crate::geometry::ImageGeometry>,
}

#[derive(Clone)]
struct CropDraft {
    rect: CropRect,
    drag_start: Option<Point>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ResizeUnits {
    #[default]
    Pixels,
    Percent,
}

#[derive(Clone)]
struct ResizeDraft {
    // Pixel dimensions are canonical: changing units never rounds the draft again.
    size: [u32; 2],
    base: [u32; 2],
    units: ResizeUnits,
    ratio: f64,
    locked: bool,
}

impl ResizeDraft {
    fn new(size: [u32; 2]) -> Self {
        Self {
            size,
            base: size,
            units: ResizeUnits::Pixels,
            ratio: size[0] as f64 / size[1] as f64,
            locked: true,
        }
    }

    fn value(&self, axis: usize) -> f64 {
        match self.units {
            ResizeUnits::Pixels => self.size[axis] as f64,
            ResizeUnits::Percent => self.size[axis] as f64 * 100. / self.base[axis] as f64,
        }
    }

    fn set_value(&mut self, axis: usize, value: f64) {
        if !value.is_finite() {
            return;
        }
        let pixels = match self.units {
            ResizeUnits::Pixels => value,
            ResizeUnits::Percent => value * self.base[axis] as f64 / 100.,
        };
        self.size[axis] = pixels.round().clamp(1., 32_768.) as u32;
        if self.locked {
            self.constrain_axis(axis);
        }
    }

    fn constrain_axis(&mut self, axis: usize) {
        let ratio = if axis == 0 {
            self.ratio
        } else {
            1.0 / self.ratio
        };
        // Bound the edited dimension too, so the partner never hits a limit
        // while the edited value continues changing the aspect ratio.
        let minimum = ratio.ceil().clamp(1.0, 32_768.0) as u32;
        let maximum = (32_768.0 * ratio).floor().clamp(minimum as f64, 32_768.0) as u32;
        self.size[axis] = self.size[axis].clamp(minimum, maximum);
        self.size[1 - axis] = (self.size[axis] as f64 / ratio)
            .round()
            .clamp(1.0, 32_768.0) as u32;
    }
}

pub(crate) const TOOLBAR_LAYOUT_VERSION: u8 = 3;

pub fn default_toolbar() -> Vec<String> {
    [
        "Select", "Arrow", "Text", "Callout", "Shapes", "Stamps", "Fill", "Blur",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

pub struct EditorState {
    locked_reference: bool,
    tool: Tool,
    shape_kind: AnnotationKind,
    shapes_3d: bool,
    area: Option<Rect>,
    select_press: Option<select_input::SelectPress>,
    region_scope: region_scope::RegionScope,
    area_mask: Vec<Point>,
    pixel_mask: Option<crate::fill::FillRegion>,
    studio: crate::studio::Options,
    extra_tools: editor_tools::State,
    precision: precision_tools::State,
    retouch: retouch_tools::State,
    connector: connector_tool::State,
    toolbar_pins: Vec<String>,
    toolbar_order: Vec<String>,
    toolbar_changed: bool,
    dock: editor_toolbar::dock::State,
    tool_preferences: ToolPreferences,
    tool_preferences_changed: bool,
    toolbar_customizer: bool,
    region_shape: RegionShape,
    region_vertices: Vec<Point>,
    area_drag: Option<area_selection::AreaDrag>,
    move_pixels: bool,
    area_aspect_ratio: Option<f64>,
    selected: Option<usize>,
    additional: Vec<usize>,
    focus_canvas: bool,
    canvas_focus_ids: Option<[egui::Id; 2]>,
    canvas_context_point: Option<(Point, f32)>,
    snapping: bool,
    snap_targets: Option<annotation_layout::SnapTargets>,
    snap_guides: Vec<annotation_layout::SnapGuide>,
    color: [u8; 4],
    stroke_width: f32,
    arrow: crate::arrow_style::ArrowStyle,
    fill: bool,
    shape_fill: Option<crate::shape_fill::ShapeFill>,
    text: String,
    font_size: f32,
    effect_size: u32,
    step_number: u32,
    step_diameter: f32,
    text_color: [u8; 4],
    eraser_diameter: f32,
    plain_text: String,
    callout_text: String,
    zoom: f32,
    fit: bool,
    gesture: Option<Gesture>,
    focus_text: bool,
    text_editor_generation: u64,
    crop: Option<CropDraft>,
    page_correction: Option<page_correction_ui::PageDraft>,
    resize: Option<ResizeDraft>,
    rotation: Option<rotation_ui::Draft>,
    resize_feedback: Option<([u32; 2], std::time::Instant)>,
    canvas_size: Option<canvas_tools::CanvasDraft>,
    canvas_resize: Option<canvas_handles::CanvasResize>,
    inspector: inspector_panel::State,
    image_effect_tab: u8,
    presets: annotation_presets::PresetState,
    stamps: stamp_panel::StampState,
    fill_tool: fill_tool::FillState,
    text_dialog: Option<text_editor::TextDraft>,
    text_style: crate::text_style::TextStyle,
    callout_style: crate::callout_style::CalloutStyle,
    layer_target: Option<annotation_layers::LayerTarget>,
    rename_layer: Option<annotation_layers::RenameDraft>,
    image_error: Option<String>,
    clipboard_status: Option<String>,
    clipboard_job: Option<annotation_clipboard::ClipboardJob>,
    text_extraction: text_extract::State,
    privacy_scan: Option<privacy_scan_ui::Review>,
    copy_confirmation: Option<(String, std::time::Instant)>,
    property_before: Option<EditState>,
    property_interacting: bool,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            locked_reference: false,
            tool: Tool::Area,
            shape_kind: AnnotationKind::Rectangle,
            shapes_3d: false,
            area: None,
            select_press: None,
            region_scope: Default::default(),
            area_mask: Vec::new(),
            pixel_mask: None,
            arrow: Default::default(),
            studio: Default::default(),
            extra_tools: Default::default(),
            precision: Default::default(),
            retouch: Default::default(),
            connector: Default::default(),
            toolbar_pins: default_toolbar(),
            toolbar_order: Vec::new(),
            toolbar_changed: false,
            dock: Default::default(),
            tool_preferences: Default::default(),
            tool_preferences_changed: false,
            toolbar_customizer: false,

            region_shape: RegionShape::Rectangle,
            region_vertices: Vec::new(),
            area_drag: None,
            move_pixels: true,
            area_aspect_ratio: None,
            selected: None,
            additional: Vec::new(),
            focus_canvas: false,
            canvas_focus_ids: None,
            canvas_context_point: None,
            snapping: true,
            snap_targets: None,
            snap_guides: Vec::new(),
            color: [230, 66, 55, 255],
            stroke_width: 4.0,
            fill: false,
            shape_fill: None,
            text: "Text".into(),
            font_size: 32.0,
            effect_size: 16,
            step_number: 1,
            step_diameter: 48.0,
            text_color: [255; 4],
            eraser_diameter: 32.0,
            plain_text: "Text".into(),
            callout_text: "Callout".into(),
            zoom: 1.0,
            fit: true,
            gesture: None,
            focus_text: false,
            text_editor_generation: 0,
            crop: None,
            page_correction: None,
            resize: None,
            rotation: None,
            resize_feedback: None,
            canvas_size: None,
            canvas_resize: None,
            inspector: Default::default(),
            image_effect_tab: 0,
            presets: Default::default(),
            stamps: Default::default(),
            fill_tool: Default::default(),
            text_dialog: None,
            text_style: Default::default(),
            callout_style: Default::default(),
            layer_target: None,
            rename_layer: None,
            image_error: None,
            clipboard_status: None,
            clipboard_job: None,
            text_extraction: Default::default(),
            privacy_scan: None,
            copy_confirmation: None,
            property_before: None,
            property_interacting: false,
        }
    }
}

impl EditorState {
    pub(crate) fn lock_reference(&mut self) {
        self.locked_reference = true;
        self.move_pixels = false;
    }

    fn extend_for_annotations(
        &self,
        document: &mut Document,
        indices: &[usize],
    ) -> Result<bool, String> {
        if self.locked_reference || !self.tool_preferences.auto_expand {
            Ok(false)
        } else {
            crate::canvas::extend_for_annotations(document, indices)
        }
    }
    pub fn with_presets(path: Result<std::path::PathBuf, String>) -> Self {
        Self {
            stamps: stamp_panel::StampState::new(
                path.clone().map(|p| p.with_file_name("signatures.json")),
            ),
            presets: annotation_presets::PresetState::new(path),
            ..Default::default()
        }
    }

    pub fn reset(&mut self) {
        let inspector = self.inspector;
        let preferences = std::mem::take(&mut self.tool_preferences);
        let preferences_changed = self.tool_preferences_changed;
        let pins = std::mem::take(&mut self.toolbar_pins);
        let order = std::mem::take(&mut self.toolbar_order);
        let toolbar_changed = self.toolbar_changed;
        let stamps = std::mem::take(&mut self.stamps);
        let mut presets = std::mem::take(&mut self.presets);
        presets.dialog = None;
        let generation = self.text_editor_generation.wrapping_add(1);
        *self = Self::default();
        self.text_editor_generation = generation;
        self.presets = presets;
        self.stamps = stamps;
        self.toolbar_pins = pins;
        self.toolbar_order = order;
        self.toolbar_changed = toolbar_changed;
        self.set_tool_preferences(preferences);
        self.tool_preferences_changed = preferences_changed;
        self.inspector = inspector;
        self.inspector.select(InspectorPanel::Styles);
    }

    /// Complete annotation gestures and discard unapplied image-tool previews
    /// before saving, hiding, exporting, or switching to another workspace.
    pub fn finish_gesture(&mut self, document: &mut Document, history: &mut EditHistory) {
        self.select_press = None;
        self.region_vertices.clear();
        self.finish_canvas_resize(document, history);
        self.finish_properties(document, history);
        self.finish_text_editor(document, history, true);
        self.finish_area_drag(document, history);
        self.finish_annotation_gesture(document, history);
        self.cancel_image_tools();
    }

    pub fn autosave_ready(&self) -> bool {
        self.gesture.is_none()
            && self.canvas_resize.is_none()
            && self.area_drag.is_none()
            && !self.extra_tools.busy()
            && !self.fill_tool.busy()
    }

    /// Empty canvas arrow keys may browse Recents; editable controls and active
    /// selections retain their own keyboard behavior.
    pub fn can_browse_recents(&self, ctx: &egui::Context, document: &Document) -> bool {
        let focused = ctx.memory(|memory| memory.focused());
        let canvas_focus =
            focused.is_none_or(|id| self.canvas_focus_ids.is_some_and(|ids| ids.contains(&id)));
        canvas_focus
            && self.autosave_ready()
            && !self.has_modal()
            && self.selected_indices(document).is_empty()
            && self.area_bounds(document).is_none()
            && self.crop.is_none()
            && !self.precision_active()
            && self.clipboard_job.is_none()
            && !self.property_interacting
    }

    /// Both image workers and dialogs block competing edits. Only dialogs
    /// should dim the workspace; short image jobs must not flash it.
    pub fn has_modal(&self) -> bool {
        self.text_dialog.is_some() || self.blocks_capture()
    }

    pub fn has_dialog(&self) -> bool {
        self.text_dialog.is_some() || self.has_non_text_dialog()
    }

    /// Capture completes the inline edit through finish_gesture before hiding.
    pub fn blocks_capture(&self) -> bool {
        self.has_non_text_dialog() || self.extra_tools.busy() || self.fill_tool.busy()
    }

    pub fn keeps_capture_workspace(&self) -> bool {
        self.blocks_capture() || self.rotation.is_some()
    }

    fn has_non_text_dialog(&self) -> bool {
        self.text_extraction.open
            || self.privacy_scan.is_some()
            || self.toolbar_customizer
            || self.stamps.is_importing()
            || self.resize.is_some()
            || self.page_correction.is_some()
            || self.canvas_size.is_some()
            || self.rename_layer.is_some()
            || self.presets.dialog.is_some()
    }

    pub fn cancel_image_tools(&mut self) {
        self.canvas_resize = None;
        self.crop = None;
        self.page_correction = None;
        self.resize = None;
        self.rotation = None;
        self.canvas_size = None;
        self.image_error = None;
        if self.tool == Tool::Crop {
            self.tool = Tool::Area;
        }
    }

    fn finish_annotation_gesture(&mut self, document: &mut Document, history: &mut EditHistory) {
        self.snap_targets = None;
        self.snap_guides.clear();
        let Some(gesture) = self.gesture.take() else {
            return;
        };
        let drawn = match gesture.kind {
            GestureKind::Draw(index) => Some(index),
            _ => None,
        };
        if drawn.is_some_and(|index| {
            document
                .annotations
                .get(index)
                .is_none_or(|a| !has_extent(a))
        }) {
            document.annotations = gesture.before.annotations;
            document.geometry = gesture.before.geometry;
            self.clear_selection();
            return;
        }
        crate::connectors::sync(document);
        let indices = gesture.changed_objects(document);
        if let Err(error) = self.extend_for_annotations(document, &indices) {
            document.annotations = gesture.before.annotations;
            document.geometry = gesture.before.geometry;
            self.image_error = Some(error);
            return;
        }
        history.commit(gesture.before, document);
        if let Some(index) = drawn {
            self.select(Some(index), document);
            self.focus_text = document.annotations[index].kind == AnnotationKind::Callout;
        }
    }

    fn activate_tool(&mut self, tool: Tool) {
        self.cancel_fill_picker();
        if self.inspector.is(InspectorPanel::Effects) {
            self.inspector.select(InspectorPanel::Styles);
        }
        self.tool = tool;
        if let Some(kind) = tool.kind() {
            self.restore_appearance(kind);
        }
        match tool {
            Tool::Callout => self.text.clone_from(&self.callout_text),
            Tool::Text => self.text.clone_from(&self.plain_text),
            _ => {}
        }
        if matches!(tool, Tool::Text | Tool::Callout) {
            self.text_editor_generation = self.text_editor_generation.wrapping_add(1);
        }
        self.image_error = None;
    }

    fn stamp_step(&mut self, at: Point, document: &mut Document, history: &mut EditHistory) {
        let Some(number) = next_step_number(document) else {
            self.image_error = Some(format!(
                "Step numbers stop at {}. Lower the highest marker number before adding another.",
                crate::document::MAX_STEP_NUMBER
            ));
            return;
        };
        let before = document.edit_state();
        let mut annotation = self.new_annotation(AnnotationKind::Step, at);
        let bounds = step_bounds(at, self.step_diameter);
        annotation.start = from_pos(bounds.min);
        annotation.end = from_pos(bounds.max);
        annotation.step_number = number;
        document.annotations.push(annotation);
        if !self.commit_object_placement(before, document, history) {
            return;
        }
        self.image_error = None;
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
        texture: &egui::TextureHandle,
        preview: &mut crate::privacy_preview::PrivacyPreview,
    ) {
        self.property_interacting = ui.input(|i| i.pointer.primary_down());
        if !self.property_interacting {
            self.finish_properties(document, history);
        }
        if self.focus_text
            && self.text_dialog.is_none()
            && let Some(index) = self.selected
        {
            self.open_text_editor(index, document.edit_state(), document);
        }
        self.poll_extra_tools(ui.ctx(), document, history);
        self.poll_fill(ui.ctx(), document, history, preview);
        self.poll_text_extraction(document);
        self.poll_color_sample(ui.ctx(), document, history);
        self.poll_retouch(ui.ctx(), document);
        let clipboard_was_busy = self.clipboard_job.is_some();
        self.poll_clipboard(document, history);
        if clipboard_was_busy && self.clipboard_job.is_none() {
            // The app toolbar precedes the canvas in this frame; repaint once
            // so the completed clipboard confirmation appears there immediately.
            ui.ctx().request_repaint();
        }
        let modal_open = self.has_modal();
        let text_input_focused = ui
            .ctx()
            .memory(|m| m.focused())
            .is_some_and(|id| egui::text_edit::TextEditState::load(ui.ctx(), id).is_some());
        if !modal_open && !text_input_focused && self.canvas_resize.is_none() {
            if self.rotation.is_some()
                && !egui::Popup::is_any_open(ui.ctx())
                && ui.is_enabled()
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            {
                self.rotation = None;
            }
            if !self.region_vertices.is_empty()
                && ui.is_enabled()
                && !egui::Popup::is_any_open(ui.ctx())
            {
                self.vertex_shortcuts(ui, document);
            }
            // Image history shortcuts also work after menu, toolbar and property
            // controls take focus. Text editors retain their own local undo.
            if ui.is_enabled() && !egui::Popup::is_any_open(ui.ctx()) {
                self.history_shortcuts(ui, document, history);
            }
            if self.precision_active()
                && !egui::Popup::is_any_open(ui.ctx())
                && ui.is_enabled()
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            {
                self.stop_precision_tool();
            }
            if self.inspector.preferences.expanded
                && !self.inspector.preferences.pinned
                && self.gesture.is_none()
                && self.area_drag.is_none()
                && !egui::Popup::is_any_open(ui.ctx())
                && ui.is_enabled()
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            {
                self.inspector.close();
            }
            if self.gesture.is_none() && self.area_drag.is_none() && ui.is_enabled() {
                // egui also matches Shift+A against plain A. Consume the more
                // specific shortcut first, even when there are no objects.
                if ui.input_mut(|i| i.consume_shortcut(&SELECT_ALL_ANNOTATIONS)) {
                    if !document.annotations.is_empty() {
                        self.select_all_annotations(document, history);
                    }
                } else if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::A)) {
                    self.select_all_image(document, history);
                }
            }
            // Escape may surrender egui's canvas focus before canvas() runs.
            // Popups and active drags still own their own cancellation.
            if self.area.is_some()
                && self.gesture.is_none()
                && self.area_drag.is_none()
                && !egui::Popup::is_any_open(ui.ctx())
                && ui.is_enabled()
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            {
                self.deselect_pixels();
            }
            self.clipboard_events(ui, document, history);
        }
        crate::appearance::input_scope(ui, !modal_open, !self.has_dialog(), |ui| {
            self.workspace_ui(ui, document, history, texture, preview);
        });
        self.customize_toolbar(ui.ctx());
        self.resize_dialog(ui.ctx(), document, history);
        self.page_correction_dialog(ui.ctx(), document, history, texture);
        self.canvas_size_dialog(ui.ctx(), document, history);
        self.layer_rename_dialog(ui.ctx(), document, history);
        self.preset_dialog(ui.ctx());
        self.text_editor_window(ui.ctx(), document, history);
        self.stamp_designer_window(ui.ctx(), document, history);
        self.text_extraction_dialog(ui.ctx(), document, history);
        self.privacy_scan_dialog(ui.ctx(), document, history);
    }

    fn workspace_ui(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
        texture: &egui::TextureHandle,
        preview: &mut crate::privacy_preview::PrivacyPreview,
    ) {
        if self
            .selected
            .is_some_and(|i| i >= document.annotations.len())
        {
            self.clear_selection();
        }
        let inspector_docked =
            self.inspector.preferences.expanded && self.inspector.preferences.pinned;
        if inspector_docked {
            inspector_panel::dock(ui, |ui| self.inspector_contents(ui, document, history));
        }
        // The toolbar belongs to the canvas. Lay it out after the pinned
        // inspector, outside the scrolling image and above the Recents strip.
        let inset = self.show_dock(ui, document, history);
        let workspace = ui.available_rect_before_wrap() - inset;
        let overlay = (self.inspector.preferences.expanded && !self.inspector.preferences.pinned)
            .then(|| inspector_panel::overlay_placement(ui, workspace));
        // Only a direct press in the canvas dismisses the overlay. Its child
        // popups and modal dialogs retain their normal focus and input behavior.
        if let Some((overlay, false)) = overlay
            && !self.precision_active()
            && ui.is_enabled()
            && !egui::Popup::is_any_open(ui.ctx())
            && ui
                .input(|input| {
                    input.events.iter().find_map(|event| match event {
                        egui::Event::PointerButton {
                            pos, pressed: true, ..
                        } if workspace.contains(*pos) && !overlay.contains(*pos) => Some(*pos),
                        _ => None,
                    })
                })
                .is_some_and(|pos| ui.ctx().layer_id_at(pos) == Some(ui.layer_id()))
        {
            self.rotation = None;
            self.inspector.close();
        }
        if self.inspector.preferences.expanded
            && let Some((overlay, _)) = overlay
        {
            inspector_panel::overlay(ui, overlay, |ui| {
                self.inspector_contents(ui, document, history)
            });
        }
        // Inline typing owns pointer input, but the image must retain its real
        // colors instead of inheriting the disabled workspace's fade.
        let workspace_opacity = ui.opacity();
        if self.text_dialog.is_some() {
            ui.set_opacity(1.);
        }
        let mut selection_workspace = workspace.intersect(ui.clip_rect());
        if inspector_docked {
            selection_workspace.max.x -= inspector_panel::DIVIDER_GRAB_RADIUS;
        }
        egui::Frame::new()
            .fill(crate::appearance::palette(ui.ctx()).stage())
            .inner_margin(egui::Margin::same(12) + inset)
            .corner_radius(8)
            .show(ui, |ui| {
                if overlay.is_some_and(|(_, dragging)| dragging) {
                    // A quick drag can uncover its press location before the
                    // canvas processes the same frame of pointer events.
                    let opacity = ui.opacity();
                    ui.disable();
                    ui.set_opacity(opacity);
                }
                self.canvas(ui, document, history, texture, preview, selection_workspace)
            });
        ui.set_opacity(workspace_opacity);
    }

    fn inspector_contents(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        ui.spacing_mut().item_spacing = Vec2::new(6., 5.);
        ui.spacing_mut().button_padding = Vec2::new(7., 4.);
        ui.spacing_mut().interact_size.y = 24.;
        if let Some(action) =
            inspector_panel::header(ui, self.inspector.preferences, !self.locked_reference)
        {
            self.finish_properties(document, history);
            match action {
                inspector_panel::HeaderAction::Close => {
                    self.rotation = None;
                    self.inspector.close();
                }
                inspector_panel::HeaderAction::TogglePin => self.inspector.toggle_pin(),
                inspector_panel::HeaderAction::Show(panel) => {
                    self.rotation = None;
                    self.show_inspector_panel(panel, document, history);
                }
            }
            ui.ctx().request_repaint();
        }
        if self.rotation.is_some() {
            egui::ScrollArea::vertical()
                .id_salt("rotation-properties")
                .auto_shrink([false, false])
                .show(ui, |ui| self.rotation_panel(ui, document, history));
            return;
        }
        if self.inspector.is(InspectorPanel::Effects) {
            egui::ScrollArea::vertical()
                .id_salt("image-effects-panel")
                .auto_shrink([false, false])
                .show(ui, |ui| self.image_effects_panel(ui, document, history));
            return;
        }
        if self.precision_active()
            && !self.fill_picker_active()
            && self.inspector.is(InspectorPanel::Styles)
        {
            egui::ScrollArea::vertical()
                .id_salt("precision-tools-panel")
                .auto_shrink([false, false])
                .show(ui, |ui| self.precision_panel(ui, document, history));
            return;
        }
        if !(self.extra_panel_active(document)
            || self.tool == Tool::Crop
            || self.inspector.is(InspectorPanel::Presets)
            || self.inspector.is(InspectorPanel::Layers)
            || self.style_kind(document) == Some(AnnotationKind::LocalAdjust)
            || (self.tool == Tool::Area && self.selected.is_none()))
        {
            self.shape_picker(ui, document, history);
            self.quick_styles(ui, document, history);
        }
        if !self.inspector.is(InspectorPanel::Layers)
            && !self.inspector.is(InspectorPanel::Presets)
            && self.tool != Tool::Crop
            && self.style_kind(document) == Some(AnnotationKind::Stamp)
        {
            self.stamp_panel(ui, document, history);
            return;
        }
        let footer = !self.inspector.is(InspectorPanel::Layers)
            && !self.inspector.is(InspectorPanel::Presets)
            && self.tool != Tool::Crop
            && (self.selected.is_some() || self.tool.kind().is_some())
            && !self.style_kind(document).is_some_and(|k| {
                k.is_area_edit() || matches!(k, AnnotationKind::Fill | AnnotationKind::LocalAdjust)
            });
        // Let the footer claim its real height before laying out the
        // scroll area. A guessed reserve lets selection controls enlarge
        // the whole workspace, refitting the canvas under a held pointer.
        ui.allocate_ui_with_layout(
            ui.available_size(),
            egui::Layout::bottom_up(egui::Align::Min),
            |ui| {
                if footer {
                    self.selection_footer(ui, document);
                    ui.separator();
                }
                ui.allocate_ui_with_layout(
                    ui.available_size(),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("annotation-inspector-scroll")
                            .max_height(ui.available_height().max(0.))
                            .min_scrolled_height(0.)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if !self.inspector.is(InspectorPanel::Layers)
                                    && !self.inspector.is(InspectorPanel::Presets)
                                    && self.extra_panel_active(document)
                                {
                                    self.extra_tools_panel(ui, document, history);
                                } else if !self.inspector.is(InspectorPanel::Layers)
                                    && !self.inspector.is(InspectorPanel::Presets)
                                    && self.additional.is_empty()
                                    && let Some(index) = self.selected.filter(|&i| {
                                        document.annotations[i].kind == AnnotationKind::LocalAdjust
                                    })
                                {
                                    self.local_adjustment_panel(ui, document, history, index);
                                } else if !self.inspector.is(InspectorPanel::Layers)
                                    && !self.inspector.is(InspectorPanel::Presets)
                                    && (self.tool == Tool::Fill
                                        || self.style_kind(document) == Some(AnnotationKind::Fill))
                                {
                                    self.fill_panel(ui, document, history);
                                } else if self.tool == Tool::Area
                                    && self.additional.is_empty()
                                    && (self.selected.is_none()
                                        || self.selected.is_some_and(|i| {
                                            document.annotations[i].kind.is_area_edit()
                                        }))
                                    && !self.inspector.is(InspectorPanel::Layers)
                                    && !self.inspector.is(InspectorPanel::Presets)
                                {
                                    self.area_inspector(ui, document, history);
                                } else if self.tool == Tool::Crop
                                    && self.inspector.is(InspectorPanel::Styles)
                                {
                                    self.crop_inspector(ui, document, history);
                                } else if self.inspector.is(InspectorPanel::Presets) {
                                    self.presets_panel(ui, document, history);
                                } else if self.inspector.is(InspectorPanel::Layers) {
                                    self.layers_panel(ui, document, history);
                                } else if self.style_kind(document) == Some(AnnotationKind::Stamp) {
                                    self.stamp_panel(ui, document, history);
                                } else {
                                    self.inspector(ui, document, history);
                                }
                            });
                    },
                );
            },
        );
    }

    pub(crate) fn reset_view_zoom(&mut self, shrink_to_fit: bool) {
        self.zoom = 1.;
        self.fit = shrink_to_fit;
    }

    /// Image-level controls share the Recents row to leave more canvas space.
    pub fn image_controls(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
        shrink_to_fit_on_open: &mut bool,
    ) {
        use crate::appearance::{self, Icon};
        ui.spacing_mut().item_spacing.x = 5.;
        ui.spacing_mut().button_padding = Vec2::new(7., 3.);
        let actions =
            appearance::icon_button(ui, "Image tools · crop, resize, rotate", Icon::Settings);
        egui::Popup::menu(&actions)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| self.canvas_menu(ui, document, history, None));
        self.history_controls(ui, document, history);
        if appearance::icon_button(ui, "Fit canvas to window", Icon::Fit).clicked() {
            self.fit = true;
        }
        let prefix = if self.fit && self.zoom < 1. {
            "Fit · "
        } else {
            ""
        };
        ui.menu_button(format!("{prefix}{:.0}% ▾", self.zoom * 100.), |ui| {
            ui.set_min_width(192.);
            ui.strong("View zoom");
            if ui.selectable_label(self.fit, "Fit to canvas").clicked() {
                self.fit = true;
                ui.close();
            }
            if ui
                .selectable_label(!self.fit && self.zoom == 1., "Actual size · 100%")
                .clicked()
            {
                self.reset_view_zoom(false);
                ui.close();
            }
            ui.separator();
            for percent in [25, 50, 75, 150, 200, 400] {
                if ui
                    .selectable_label(
                        !self.fit && (self.zoom * 100. - percent as f32).abs() < 0.1,
                        format!("{percent}%"),
                    )
                    .clicked()
                {
                    self.fit = false;
                    self.zoom = percent as f32 / 100.;
                    ui.close();
                }
            }
            ui.separator();
            if appearance::zoom_slider(ui, &mut self.zoom, 0.05..=8.).changed() {
                self.fit = false;
            }
            ui.separator();
            if appearance::checkbox(ui, shrink_to_fit_on_open, "Shrink large images on open")
                .changed()
            {
                self.reset_view_zoom(*shrink_to_fit_on_open);
            }
        })
        .response
        .hover_hint("Canvas zoom · Pinch or Ctrl-scroll over the image to zoom");
        if appearance::icon_button(
            ui,
            "Quick Effects · edges, shadow, border, grayscale",
            Icon::Effects,
        )
        .clicked()
        {
            self.open_image_effects(document, history);
        }
        let [width, height] = document.output_size();
        ui.label(
            egui::RichText::new(format!("{width} × {height} px"))
                .size(11.)
                .color(appearance::palette(ui.ctx()).muted),
        )
        .hover_hint("Image dimensions · Use the image tools menu to resize");
        let info = appearance::info_button(
            ui,
            "Canvas information",
            Icon::View,
            appearance::TileTone::Blue,
        );
        egui::Popup::menu(&info).show(|ui| self.image_info(ui, document));
        if let Some(error) = &self.image_error {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(error)
                        .small()
                        .color(crate::dialogs::DANGER),
                )
                .truncate(),
            )
            .hover_hint(error);
        } else if let Some(status) = &self.clipboard_status {
            ui.add(egui::Label::new(egui::RichText::new(status).small()).truncate())
                .hover_hint(status);
        }
    }

    fn image_info(&mut self, ui: &mut egui::Ui, document: &Document) {
        use crate::appearance::{self, Icon, TileTone};
        use annotation_layers::{LayerTarget, paint_layer_badge};
        use inspector_widgets::{Glyph, paint_glyph};

        let palette = appearance::palette(ui.ctx());
        let [width, height] = document.output_size();
        ui.set_width(252.);
        ui.spacing_mut().item_spacing.y = 5.;
        ui.horizontal(|ui| {
            appearance::info_badge(ui, Icon::View, TileTone::Blue, 36.);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.;
                ui.label(egui::RichText::new("Canvas").size(11.).color(palette.muted));
                ui.label(
                    egui::RichText::new(format!("{width} × {height} px"))
                        .size(17.)
                        .strong(),
                );
            });
        });
        ui.separator();
        let count = document.annotations.len();
        ui.label(
            egui::RichText::new(format!("Objects · {count}"))
                .size(12.)
                .strong(),
        );
        if count > 0 {
            let selected = self.selected_indices(document);
            egui::ScrollArea::vertical()
                .max_height(150.)
                .show_rows(ui, 24., count, |ui, rows| {
                    for row in rows {
                        let index = count - 1 - row;
                        let annotation = &document.annotations[index];
                        let active = selected.binary_search(&index).is_ok();
                        let label = LayerTarget::Annotation(index).label(document);
                        ui.horizontal(|ui| {
                            let (badge, _) =
                                ui.allocate_exact_size(Vec2::splat(24.), Sense::hover());
                            ui.painter().rect_filled(
                                badge,
                                5.,
                                if active {
                                    palette.cream
                                } else {
                                    appearance::surface(ui.ctx())
                                },
                            );
                            paint_layer_badge(ui, badge, annotation);
                            ui.add_sized(
                                [158., 24.],
                                egui::Label::new(egui::RichText::new(&label).size(12.).color(
                                    if annotation.visible() {
                                        palette.ink
                                    } else {
                                        palette.muted
                                    },
                                ))
                                .truncate(),
                            )
                            .hover_hint(&label);
                            if !annotation.visible() {
                                let (rect, response) =
                                    ui.allocate_exact_size(Vec2::splat(15.), Sense::hover());
                                appearance::icon(
                                    ui.painter(),
                                    rect.center(),
                                    Icon::Eye,
                                    palette.muted,
                                    12.,
                                );
                                ui.painter().line_segment(
                                    [rect.left_bottom(), rect.right_top()],
                                    Stroke::new(1_f32, palette.muted),
                                );
                                response.hover_hint("Hidden layer");
                            }
                            if annotation.locked() {
                                let (rect, response) =
                                    ui.allocate_exact_size(Vec2::splat(15.), Sense::hover());
                                paint_glyph(
                                    ui.painter(),
                                    rect.center(),
                                    Glyph::Lock(true),
                                    palette.muted,
                                    12.,
                                );
                                response.hover_hint("Locked layer");
                            }
                        });
                    }
                });
            if appearance::toolbar_action_button(ui, "Open Layers", Icon::Layers, true, false)
                .clicked()
            {
                self.inspector.show(InspectorPanel::Layers);
                ui.close();
            }
            ui.separator();
        }
        ui.horizontal(|ui| {
            appearance::info_badge(ui, Icon::Copy, TileTone::Teal, 28.);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.;
                ui.label(
                    egui::RichText::new(self.copy_scope(document))
                        .size(12.)
                        .strong(),
                );
                ui.label(
                    egui::RichText::new("Includes visible layers and effects")
                        .size(11.)
                        .color(palette.muted),
                );
            });
        })
        .response
        .hover_hint("Press Command+A on Mac or Ctrl+A on Windows to select all. Press Escape to clear the selection.");
    }

    fn apply_geometry(
        &mut self,
        document: &mut Document,
        history: &mut EditHistory,
        geometry: ImageGeometry,
    ) -> bool {
        if self.locked_reference {
            return false;
        }
        if let Err(error) = geometry.validate(original_size(document)) {
            self.image_error = Some(error);
            return false;
        }
        let before = document.edit_state();
        document.geometry = geometry;
        history.commit(before, document);
        self.fit = true;
        self.focus_canvas = true;
        self.image_error = None;
        true
    }

    fn rotate(&mut self, document: &mut Document, history: &mut EditHistory, clockwise: bool) {
        self.finish_gesture(document, history);
        let mut geometry = document.geometry;
        geometry.quarter_turns = (geometry.quarter_turns + if clockwise { 1 } else { 3 }) % 4;
        std::mem::swap(&mut geometry.flip_horizontal, &mut geometry.flip_vertical);
        if let Some(size) = &mut geometry.resize {
            size.swap(0, 1);
        }
        if let Some(size) = &mut geometry.rotation_input_size {
            size.swap(0, 1);
        }
        self.apply_geometry(document, history, geometry);
    }

    fn flip(&mut self, document: &mut Document, history: &mut EditHistory, horizontal: bool) {
        self.finish_gesture(document, history);
        let mut geometry = document.geometry;
        geometry.angle = -geometry.angle;
        if horizontal {
            geometry.flip_horizontal = !geometry.flip_horizontal;
        } else {
            geometry.flip_vertical = !geometry.flip_vertical;
        }
        self.apply_geometry(document, history, geometry);
    }

    fn apply_crop(&mut self, document: &mut Document, history: &mut EditHistory) {
        let Some(crop) = &self.crop else { return };
        let geometry = with_crop(document, Some(crop.rect));
        if self.apply_geometry(document, history, geometry) {
            self.crop = None;
            self.tool = Tool::Area;
        }
    }

    fn crop_inspector(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        ui.heading("Crop image");
        ui.add_space(8.0);
        ui.label("Drag an area on the image, or enter an exact crop below.");
        ui.add_space(12.0);
        let original = original_size(document);
        let Some(crop) = &mut self.crop else { return };
        ui.weak("Original image pixels");
        egui::Grid::new("crop-dimensions")
            .spacing(Vec2::new(12.0, 8.0))
            .show(ui, |ui| {
                ui.label("Left");
                ui.add(
                    egui::DragValue::new(&mut crop.rect.x)
                        .range(0..=original[0] - 1)
                        .speed(1),
                );
                ui.end_row();
                ui.label("Top");
                ui.add(
                    egui::DragValue::new(&mut crop.rect.y)
                        .range(0..=original[1] - 1)
                        .speed(1),
                );
                ui.end_row();
                crop.rect.width = crop.rect.width.min(original[0] - crop.rect.x).max(1);
                crop.rect.height = crop.rect.height.min(original[1] - crop.rect.y).max(1);
                ui.label("Width");
                ui.add(
                    egui::DragValue::new(&mut crop.rect.width)
                        .range(1..=original[0] - crop.rect.x)
                        .speed(1),
                );
                ui.end_row();
                ui.label("Height");
                ui.add(
                    egui::DragValue::new(&mut crop.rect.height)
                        .range(1..=original[1] - crop.rect.y)
                        .speed(1),
                );
                ui.end_row();
            });
        ui.add_space(14.0);
        let preview = with_crop(document, Some(crop.rect)).output_size(original);
        ui.strong(format!("{} × {} px output", preview[0], preview[1]));
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.button("Apply crop").clicked() {
                self.apply_crop(document, history);
            }
            if ui.button("Cancel").clicked() {
                self.cancel_image_tools();
            }
        });
        ui.add_space(8.0);
        if ui
            .add_enabled(
                document.geometry.crop.is_some(),
                egui::Button::new("Restore full image"),
            )
            .hover_hint("Remove the crop while keeping rotation and output scale")
            .clicked()
        {
            let geometry = with_crop(document, None);
            if self.apply_geometry(document, history, geometry) {
                self.cancel_image_tools();
            }
        }
        ui.add_space(14.0);
        ui.weak("Your original image and all annotations remain in the project, including content outside the crop.");
    }

    fn resize_dialog(
        &mut self,
        ctx: &egui::Context,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        let Some(draft) = &mut self.resize else {
            return;
        };
        let mut apply = false;
        let mut cancel = false;
        let mut candidate = document.geometry;
        let original = original_size(document);
        let modal = Dialog::new("Resize image", "Scale the image and its editable annotations.", DialogIcon::Resize, 390.).modal(ctx, egui::Id::new("resize-image"), |ui| {
            ui.weak(format!("Current: {} × {} px", draft.base[0], draft.base[1]));
            ui.horizontal(|ui| {
                ui.label("Units");
                let units = egui::ComboBox::from_id_salt("resize-units")
                    .selected_text(if draft.units == ResizeUnits::Pixels { "Pixels" } else { "Percent" })
                    .width(112.)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut draft.units, ResizeUnits::Pixels, "Pixels");
                        ui.selectable_value(&mut draft.units, ResizeUnits::Percent, "Percent");
                    });
                units.response.widget_info(|| {
                    let mut info = egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, ui.is_enabled(), "Image units");
                    info.current_text_value = Some(if draft.units == ResizeUnits::Pixels { "Pixels" } else { "Percent" }.to_owned());
                    info
                });
            });
            egui::Grid::new("resize-dimensions").spacing(Vec2::new(16.0, 8.0)).show(ui, |ui| {
                for (axis, label) in ["Width", "Height"].iter().enumerate() {
                    ui.label(*label);
                    let mut value = draft.value(axis);
                    let (minimum, maximum, suffix) = match draft.units {
                        ResizeUnits::Pixels => (1., 32_768., " px"),
                        ResizeUnits::Percent => (100. / draft.base[axis] as f64, 3_276_800. / draft.base[axis] as f64, " %"),
                    };
                    let field = ui.add(egui::DragValue::new(&mut value)
                        .range(minimum..=maximum).speed(if draft.units == ResizeUnits::Pixels { 1. } else { 0.1 })
                        .max_decimals(if draft.units == ResizeUnits::Pixels { 0 } else { 2 }).suffix(suffix));
                    field.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::DragValue, ui.is_enabled(), format!("Image {label}")));
                    if field.changed() {
                        draft.set_value(axis, value);
                    }
                    ui.end_row();
                }
            });
            if crate::appearance::checkbox(ui, &mut draft.locked, "Lock aspect ratio").changed() && draft.locked {
                draft.ratio = draft.size[0] as f64 / draft.size[1] as f64;
            }
            if draft.units == ResizeUnits::Percent {
                ui.small("100% is the image size when this dialog opened.");
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("Presets:");
                for percent in [25, 50, 125, 150, 100] {
                    let label = if percent == 100 { "Set to original".to_owned() } else { format!("{percent}%") };
                    let size = canvas_menu::scaled_size(document, percent, percent != 100);
                    let mut geometry = document.geometry;
                    geometry.resize = Some(size);
                    if ui.add_enabled(geometry.validate(original).is_ok(), egui::Button::new(label))
                        .hover_hint(if percent == 100 {
                            "Restore unscaled dimensions, keeping crop and rotation. Apply resize to confirm."
                        } else {
                            "Percentage of the image size when this dialog opened. Apply resize to confirm."
                        })
                        .clicked() {
                        draft.size = size;
                        draft.ratio = size[0] as f64 / size[1] as f64;
                    }
                }
            });
            candidate.resize = (draft.size != candidate.rotated_size(original)).then_some(draft.size);
            let validation = candidate.validate(original);
            ui.strong(format!("New size: {} × {} px", draft.size[0], draft.size[1]));
            ui.small("Original pixels and editable annotations stay in your project.");
            if let Err(error) = &validation {
                dialogs::notice(ui, DialogIcon::Info, "Check dimensions", error, true);
            }
            dialogs::actions(ui, |ui| {
                cancel = dialogs::secondary(ui, "Cancel", DialogIcon::Close).clicked();
                apply = dialogs::button(ui, "Apply resize", DialogIcon::Resize, dialogs::Action::Primary, validation.is_ok()).clicked();
            });
        });
        let fit = self.fit;
        if apply && self.apply_geometry(document, history, candidate) {
            self.fit = fit;
            self.confirm_resize(document);
            self.resize = None;
        } else if cancel || modal.should_close() {
            self.resize = None;
            self.image_error = None;
        }
    }

    fn inspector(&mut self, ui: &mut egui::Ui, document: &mut Document, history: &mut EditHistory) {
        if self
            .selected
            .and_then(|i| document.annotations.get(i))
            .is_some_and(|a| a.kind.is_area_edit())
        {
            self.area_inspector(ui, document, history);
            return;
        }
        let selected_count = self.selected_indices(document).len();
        if selected_count > 0 && !self.can_edit_selection(document) {
            ui.strong("Selection is locked");
            ui.label("Unlock it in Layers to change its appearance or position.");
        } else if selected_count > 1 {
            ui.strong(format!("{selected_count} annotations selected"));
            ui.small("Drag to move together. Drag a corner to resize.");
        } else if self.tool == Tool::Eraser && self.selected.is_none() {
            ui.strong("Eraser");
            if object_properties::slider(
                ui,
                &mut self.eraser_diameter,
                1.0..=512.0,
                "Diameter",
                " px",
            ) {
                self.remember_eraser_diameter();
            }
            ui.small("Erase pen strokes. Original pixels stay intact.");
        } else if let Some(kind) = self.style_kind(document) {
            ui.horizontal(|ui| {
                ui.strong(format!("{} properties", quick_styles::kind_name(kind)));
                if self.selected.is_some() {
                    ui.weak("Selected");
                }
            });
            ui.add_space(4.);
            if kind == AnnotationKind::Blur {
                self.privacy_scan_button(ui, document, history, true);
                ui.add_space(6.);
            }
            if self.object_controls(ui, kind) {
                self.apply_inspector(document, history);
            }
            if kind.supports_rotation() {
                self.object_rotation_control(ui, document, history);
            }
            if matches!(kind, AnnotationKind::Text | AnnotationKind::Callout) {
                if let Some(index) = self.selected {
                    if ui.button("Edit text…").clicked() {
                        self.finish_properties(document, history);
                        self.open_text_editor(index, document.edit_state(), document);
                    }
                } else {
                    ui.small("Click the image to write text.");
                }
            }
        } else {
            ui.strong("Select an annotation");
            ui.small("Click artwork to adjust it here or with the floating controls.");
        }
    }

    fn apply_inspector(&mut self, document: &mut Document, history: &mut EditHistory) {
        if self.selected.is_some() && !self.can_edit_selection(document) {
            return;
        }
        if self.selected_indices(document).len() > 1 {
            return;
        }
        let kind = self
            .selected
            .and_then(|index| document.annotations.get(index))
            .map(|a| a.kind)
            .or(self.tool.kind());
        if let Some(kind) = kind {
            self.remember_appearance(kind);
        }
        let Some(index) = self.selected else { return };
        let before = document.edit_state();
        if let Some(annotation) = document.annotations.get_mut(index) {
            if annotation.kind == AnnotationKind::Arrow {
                annotation.arrow = self.arrow.clone();
            } else if annotation.kind.is_shape() {
                annotation.arrow.pattern = self.arrow.pattern;
                annotation.shape_fill = self.shape_fill;
            }
            if annotation.kind.is_studio() {
                annotation.studio = self.studio.clone();
            }
            if matches!(
                annotation.kind,
                AnnotationKind::Text | AnnotationKind::Callout
            ) {
                let old = crate::rich_text::Formatting::base(annotation);
                let current = crate::rich_text::Formatting {
                    style: self.text_style.clone(),
                    size: self.font_size,
                    color: if annotation.kind == AnnotationKind::Callout {
                        self.text_color
                    } else {
                        self.color
                    },
                };
                current.apply(annotation, 0..0, &old, false, false);
                if self.text != annotation.text {
                    annotation.text.clone_from(&self.text);
                    annotation.text_runs.clear();
                }
            }
            if annotation.kind.is_effect() {
                annotation.effect_size = self.effect_size;
            } else {
                annotation.color = self.color;
                match annotation.kind {
                    AnnotationKind::Step => {
                        annotation.step_number = self.step_number;
                        annotation.text_color = self.text_color;
                        let current = interaction_bounds(annotation);
                        if self.step_diameter != current.width() {
                            let bounds =
                                step_bounds(from_pos(current.center()), self.step_diameter);
                            annotation.start = from_pos(bounds.min);
                            annotation.end = from_pos(bounds.max);
                            self.step_diameter = bounds.width();
                        }
                    }
                    AnnotationKind::Callout => {
                        annotation.callout_style = self.callout_style;
                    }
                    AnnotationKind::Text | AnnotationKind::Highlighter => {}
                    _ => {
                        annotation.stroke_width = self.stroke_width;
                        annotation.fill = self.fill;
                    }
                }
            }
        }
        if let Some(a) = document.annotations.get(index) {
            self.sync_fill_selection(a);
        }
        crate::connectors::sync(document);
        self.record_properties(before, document, history);
    }

    fn canvas(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
        texture: &egui::TextureHandle,
        preview: &mut crate::privacy_preview::PrivacyPreview,
        selection_workspace: Rect,
    ) {
        crate::connectors::sync(document);
        let feedback_bounds = ui.available_rect_before_wrap();
        let viewport = ui.available_size().max(Vec2::splat(1.0));
        let [width, height] = document.output_size();
        let image_size = Vec2::new(width as f32, height as f32);
        if self.fit && self.canvas_resize.is_none() {
            let fitted = canvas_handles::fit_scale(viewport, image_size);
            if self.zoom != fitted {
                self.zoom = fitted;
                // The zoom readout is drawn before the canvas determines its fit.
                ui.ctx().request_repaint();
            }
        }
        let pinch_offset = crate::canvas_zoom::prepare_with_gutter(
            ui,
            "annotation-canvas-scroll",
            &mut self.zoom,
            &mut self.fit,
            true,
            self.gesture.is_none() && self.area_drag.is_none() && self.canvas_resize.is_none(),
            canvas_handles::GUTTER,
        );
        let scale = self.zoom;
        let image_size = image_size * scale;
        let mut scroll = egui::ScrollArea::both().id_salt("annotation-canvas-scroll");
        if let Some(offset) = pinch_offset {
            scroll = scroll.scroll_offset(offset);
        }
        scroll
            .auto_shrink([false, false])
            .scroll_source(egui::scroll_area::ScrollSource {
                drag: false,
                ..Default::default()
            })
            .show_viewport(ui, |ui, visible| {
                let (space, _) = ui.allocate_exact_size(
                    visible
                        .size()
                        .max(image_size + Vec2::splat(canvas_handles::GUTTER * 2.)),
                    Sense::hover(),
                );
                let rect =
                    Rect::from_min_size(space.min + (space.size() - image_size) * 0.5, image_size);
                crate::canvas_zoom::remember(
                    ui,
                    "annotation-canvas-scroll",
                    rect,
                    Rect::from_min_size(space.min + visible.min.to_vec2(), visible.size())
                        .intersect(ui.clip_rect()),
                    Some(region_scope::bar_id()),
                );
                let (canvas_resizing, painted_resize) =
                    if self.locked_reference || self.precision_active() {
                        (false, false)
                    } else {
                        self.canvas_resize_ui(ui, document, history, rect, scale, viewport)
                    };
                if painted_resize {
                    return;
                }
                let stamp_payload =
                    egui::DragAndDrop::has_payload_of_type::<crate::stamps::StampSource>(ui.ctx());
                let draw_in_margin = self.draws_objects() || stamp_payload;
                let select_in_margin =
                    !self.precision_active() && matches!(self.tool, Tool::Select | Tool::Area);
                // The frame padding is visible workspace, outside the scroll
                // viewport. Keep its input separate from the scrollbars.
                let in_selection_padding = |position| {
                    select_in_margin
                        && selection_workspace.contains(position)
                        && !feedback_bounds.contains(position)
                };
                let hit_rect = if draw_in_margin || select_in_margin {
                    space
                } else if self.selected.is_some()
                    || (self.tool == Tool::Area && self.area_bounds(document).is_some())
                {
                    rect.expand(8.)
                } else {
                    rect
                };
                // The margin owns focus independently: using the image response
                // for an outside click loses focus again on release.
                let margin_response = ui.interact(
                    space,
                    ui.id().with("annotation-canvas-margin"),
                    Sense::click(),
                );
                let response = ui.interact(
                    hit_rect,
                    ui.id().with("annotation-canvas"),
                    Sense::click_and_drag(),
                );
                self.canvas_focus_ids = Some([response.id, margin_response.id]);
                for id in [response.id, margin_response.id] {
                    ui.memory_mut(|memory| {
                        memory.set_focus_lock_filter(
                            id,
                            egui::EventFilter {
                                horizontal_arrows: true,
                                vertical_arrows: true,
                                ..Default::default()
                            },
                        )
                    });
                }
                if self.focus_canvas {
                    response.request_focus();
                    self.focus_canvas = false;
                }
                // Read the original press event: egui clears press_origin on
                // release, so a quick press/move/release in one frame would
                // otherwise never begin a gesture. Clip and layer checks keep
                // inspector controls, scrollbars, and popups from drawing.
                let press = ui.input(|i| {
                    i.events.iter().find_map(|event| match event {
                        egui::Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed: true,
                            modifiers,
                        } => Some((*pos, *modifiers)),
                        _ => None,
                    })
                });
                if (ui.is_enabled() && !canvas_resizing)
                    && !self.precision_active()
                    && self.selected.is_some()
                    && let Some((position, _)) = press
                    && space.intersect(ui.clip_rect()).contains(position)
                    && !hit_rect.contains(position)
                    && ui.ctx().layer_id_at(position) == Some(ui.layer_id())
                {
                    margin_response.request_focus();
                    self.finish_annotation_gesture(document, history);
                    self.clear_selection();
                }
                self.precision_canvas_input(ui, &response, rect, scale, document, history);
                if (ui.is_enabled() && !canvas_resizing)
                    && !self.precision_active()
                    && !matches!(
                        self.tool,
                        Tool::Fill | Tool::Wand | Tool::Pen | Tool::Eraser
                    )
                    && let Some((position, modifiers)) = press
                    && (hit_rect.intersect(ui.clip_rect()).contains(position)
                        || in_selection_padding(position))
                    && ui.ctx().layer_id_at(position) == Some(ui.layer_id())
                {
                    response.request_focus();
                    self.finish_annotation_gesture(document, history);
                    if self.tool == Tool::Stamp && self.stamps.placement_stopped() {
                        self.activate_tool(Tool::Area);
                    }
                    let point = if self.draws_objects()
                        || self.tool == Tool::Select
                        || (self.tool == Tool::Area
                            && (self.area.is_none()
                                || (!rect.contains(position)
                                    && !self.over_area_handle(
                                        object_point(position, rect, scale, document),
                                        document,
                                    ))))
                    {
                        object_point(position, rect, scale, document)
                    } else {
                        image_point(position, rect, scale, document)
                    };
                    if self.tool == Tool::Area
                        && self.region_shape == RegionShape::Polygon
                        && !(self.over_area_handle(point, document)
                            || self.inside_area(point, document))
                    {
                        self.add_region_vertex(point, scale, document);
                    } else if self.tool == Tool::Crop {
                        if let Some(crop) = &mut self.crop {
                            crop.drag_start = Some(point);
                            crop.rect = crop_between(point, point, document);
                        }
                    } else if self.tool == Tool::CutOut {
                        self.begin_area_drag(point, document);
                    } else if matches!(self.tool, Tool::Area | Tool::Select) {
                        self.press_select(position, point, scale, modifiers, document);
                    } else if !self
                        .press_drawing_object(position, point, scale, modifiers, document)
                    {
                        self.begin_tool_gesture(point, document);
                    }
                }

                let canvas_input = ui.is_enabled() && !canvas_resizing;
                let mut selection_press_handled = canvas_input
                    && self.tool != Tool::Pen
                    && self.settle_select_press(ui, scale, document);
                if selection_press_handled && self.area_drag.is_some() {
                    response.request_focus();
                }

                // Keep every pointer sample, including a complete quick scribble
                // in one frame. Reading only interact_pos would discard corners.
                if canvas_input && matches!(self.tool, Tool::Pen | Tool::Eraser) {
                    let events = ui.input(|i| i.events.clone());
                    let bypass_snap = ui.input(|i| i.modifiers.alt);
                    for event in events {
                        match event {
                            egui::Event::PointerButton {
                                pos,
                                button: PointerButton::Primary,
                                pressed: true,
                                modifiers,
                            } if hit_rect.intersect(ui.clip_rect()).contains(pos)
                                && ui.ctx().layer_id_at(pos) == Some(ui.layer_id()) =>
                            {
                                response.request_focus();
                                self.finish_annotation_gesture(document, history);
                                let at = object_point(pos, rect, scale, document);
                                if !self.press_drawing_object(pos, at, scale, modifiers, document) {
                                    self.begin_tool_gesture(at, document);
                                }
                            }
                            egui::Event::PointerMoved(pos)
                            | egui::Event::PointerButton {
                                pos,
                                button: PointerButton::Primary,
                                pressed: false,
                                ..
                            } => {
                                let released = matches!(event, egui::Event::PointerButton { .. });
                                selection_press_handled |=
                                    self.resolve_select_motion(pos, released, scale, document);
                                if self.gesture.is_some() {
                                    self.update_snapped_gesture(
                                        object_point(pos, rect, scale, document),
                                        document,
                                        bypass_snap,
                                    );
                                    if released {
                                        self.finish_annotation_gesture(document, history);
                                        self.reconcile_selection(document);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                if !canvas_input
                    || !ui.input(|i| i.focused && i.pointer.button_down(PointerButton::Primary))
                {
                    self.select_press = None;
                }

                let mut stamp_dropped = false;
                if ui.is_enabled()
                    && !canvas_resizing
                    && let Some(position) = ui.input(|i| i.pointer.interact_pos())
                    && rect.intersect(ui.clip_rect()).contains(position)
                    && egui::DragAndDrop::has_payload_of_type::<crate::library_panel::RecentDrag>(
                        ui.ctx(),
                    )
                    && let Some(recent) =
                        response.dnd_release_payload::<crate::library_panel::RecentDrag>()
                {
                    self.drop_recent(
                        ui.ctx(),
                        recent.0.clone(),
                        object_point(position, rect, scale, document),
                        document,
                    );
                    response.request_focus();
                    stamp_dropped = true;
                }
                if (ui.is_enabled() && !canvas_resizing)
                    && let Some(position) = ui.input(|i| i.pointer.interact_pos())
                    && hit_rect.intersect(ui.clip_rect()).contains(position)
                    && let Some(source) =
                        response.dnd_release_payload::<crate::stamps::StampSource>()
                {
                    self.stamps.source = (*source).clone();
                    self.place_stamp(
                        object_point(position, rect, scale, document),
                        document,
                        history,
                    );
                    response.request_focus();
                    stamp_dropped = true;
                }

                if !stamp_dropped
                    && !self.precision_active()
                    && response.clicked_by(PointerButton::Primary)
                {
                    response.request_focus();
                    if let Some(position) = response.interact_pointer_pos() {
                        let point = object_point(position, rect, scale, document);
                        if (self.tool == Tool::Select || selection_press_handled)
                            && response.double_clicked()
                            && self.selected_indices(document).len() == 1
                            && let Some(index) = self.selected
                        {
                            self.open_text_editor(index, document.edit_state(), document);
                        } else if !selection_press_handled && self.gesture.is_none() {
                            match self.tool {
                                Tool::Text => {
                                    let before = document.edit_state();
                                    let mut annotation =
                                        self.new_annotation(AnnotationKind::Text, point);
                                    if annotation.text.is_empty() {
                                        annotation.text = "Text".into();
                                    }
                                    document.annotations.push(annotation);
                                    self.open_text_editor(
                                        document.annotations.len() - 1,
                                        before,
                                        document,
                                    );
                                }
                                Tool::Wand => self.place_wand(ui.ctx(), point, document),
                                Tool::Step => self.stamp_step(point, document, history),
                                Tool::Fill => self.place_fill(ui.ctx(), point, document),
                                Tool::Stamp if !self.stamps.placement_stopped() => {
                                    self.place_stamp(point, document, history)
                                }
                                _ => {}
                            }
                        }
                    }
                }
                if self.tool == Tool::Crop
                    && (ui.is_enabled() && !canvas_resizing)
                    && let Some(crop) = &mut self.crop
                {
                    if let Some(start) = crop.drag_start
                        && let Some(position) = ui.input(|i| i.pointer.interact_pos())
                    {
                        crop.rect = crop_between(
                            start,
                            image_point(position, rect, scale, document),
                            document,
                        );
                    }
                    if !ui.input(|i| i.pointer.button_down(PointerButton::Primary)) {
                        crop.drag_start = None;
                    }
                }
                if self.area_drag.is_some() && (ui.is_enabled() && !canvas_resizing) {
                    // A late Shift press can also constrain the current ellipse.
                    if self.region_shape == RegionShape::Ellipse
                        && ui.input(|i| i.modifiers.shift)
                        && let Some(drag) = &mut self.area_drag
                    {
                        drag.circle = true;
                    }
                    for position in ui.input(|i| {
                        i.events
                            .iter()
                            .filter_map(|event| match event {
                                egui::Event::PointerMoved(p)
                                | egui::Event::PointerButton {
                                    pos: p,
                                    button: PointerButton::Primary,
                                    pressed: false,
                                    ..
                                } => Some(*p),
                                _ => None,
                            })
                            .collect::<Vec<_>>()
                    }) {
                        self.update_area_drag(
                            self.area_drag_point(position, rect, scale, document),
                            document,
                        );
                    }
                    if let Some(position) = ui.input(|i| i.pointer.interact_pos()) {
                        self.update_area_drag(
                            self.area_drag_point(position, rect, scale, document),
                            document,
                        );
                    }
                    if !ui.input(|i| i.pointer.button_down(PointerButton::Primary)) {
                        self.finish_area_drag(document, history);
                    }
                }
                if self.gesture.is_some()
                    && !matches!(self.tool, Tool::Pen | Tool::Eraser)
                    && (ui.is_enabled() && !canvas_resizing)
                    && let Some(position) = ui.input(|i| i.pointer.interact_pos())
                {
                    let point = object_point(position, rect, scale, document);
                    self.update_snapped_gesture(point, document, ui.input(|i| i.modifiers.alt));
                }
                if self.gesture.is_some()
                    && !ui.input(|i| i.pointer.button_down(PointerButton::Primary))
                {
                    self.finish_annotation_gesture(document, history);
                    self.reconcile_selection(document);
                }
                // egui may surrender focus on Escape before this response is
                // inspected. A gesture still owns cancellation until release.
                if (response.has_focus()
                    || margin_response.has_focus()
                    || self.gesture.is_some()
                    || self.area_drag.is_some())
                    && (ui.is_enabled() && !canvas_resizing)
                {
                    self.keyboard(ui, document, history);
                }
                // A completed pixel/raster move can enlarge the canvas in this
                // frame. Paint with its new dimensions immediately, never squeeze
                // the new composition into the old canvas for one frame.
                let (rect, scale) = if document.output_size() != [width, height] {
                    let [w, h] = document.output_size();
                    let size = egui::vec2(w as f32, h as f32);
                    if self.fit {
                        self.zoom = canvas_handles::fit_scale(viewport, size);
                    }
                    let size = size * self.zoom;
                    ui.ctx().request_repaint();
                    (
                        Rect::from_min_size(
                            space.min
                                + (visible
                                    .size()
                                    .max(size + Vec2::splat(canvas_handles::GUTTER * 2.))
                                    - size)
                                    * 0.5,
                            size,
                        ),
                        self.zoom,
                    )
                } else {
                    (rect, scale)
                };
                // Only the presentation grows while dragging. The real geometry
                // and selection coordinates remain stable until release/cancel.
                // Invalid growth is rejected by finish_area_drag; keep the current
                // canvas visible in the meantime rather than show a blank frame.
                let object_expansion = self
                    .object_canvas_preview(document, rect, scale)
                    .ok()
                    .flatten();
                let expansion = self
                    .area_drag_preview(document, rect, scale)
                    .ok()
                    .flatten()
                    .or(object_expansion);
                let display_document = expansion.as_ref().map_or(&*document, |(doc, _)| doc);
                let live_fit = self.fit && expansion.is_some();
                let (paint_rect, display_scale) = if live_fit {
                    let [w, h] = display_document.output_size();
                    let size = egui::vec2(w as f32, h as f32);
                    let zoom = canvas_handles::fit_scale(viewport, size);
                    (Rect::from_center_size(rect.center(), size * zoom), zoom)
                } else {
                    (
                        expansion.as_ref().map_or(rect, |(_, bounds)| *bounds),
                        scale,
                    )
                };
                let stable_frame = self
                    .area_drag_texture_frame(document, rect, scale, ui.clip_rect())
                    .ok()
                    .flatten()
                    .or_else(|| {
                        self.object_canvas_texture_frame(document, rect, scale, ui.clip_rect())
                            .ok()
                            .flatten()
                    });
                let (paint_document, _) = stable_frame
                    .as_ref()
                    .or(expansion.as_ref())
                    .map_or((&*document, rect), |(doc, bounds)| (doc, *bounds));
                let retouch_preview = self.retouch_preview(paint_document);
                let paint_document = retouch_preview.as_ref().unwrap_or(paint_document);
                // Keep the original editable text in the document, but omit its
                // painted copy while the on-canvas TextEdit owns the glyphs.
                let text_preview = self.text_dialog.as_mut().map(|draft| {
                    draft.canvas = Some((rect.min, scale, ui.clip_rect()));
                    let mut text_preview = paint_document.clone();
                    if let Some(annotation) = text_preview.annotations.get_mut(draft.index)
                        && annotation.text_style.path.is_none()
                    {
                        annotation.text.clear();
                        annotation.text_runs.clear();
                    }
                    text_preview
                });
                let paint_document = text_preview.as_ref().unwrap_or(paint_document);
                let mut presentation = paint_document.geometry;
                if stable_frame.is_some() {
                    // Sample the fixed retained canvas, but display only the current
                    // visible window at its live-fit size. UVs keep their fixed grid.
                    presentation.canvas =
                        Some(paint_document.geometry.canvas_rect(original_size(document)));
                    presentation.viewport =
                        Some(display_document.geometry.view_rect(original_size(document)));
                    presentation.resize = display_document.geometry.resize;
                }
                ui.painter().add(
                    egui::Shadow {
                        offset: [0, 3],
                        blur: 12,
                        spread: 0,
                        color: Color32::from_black_alpha(44),
                    }
                    .as_shape(paint_rect, 3),
                );
                let painter = ui
                    .painter()
                    .with_clip_rect(paint_rect.intersect(ui.clip_rect()));
                // Process edits before asking for a texture, so a newly added or
                // moved privacy region can never reveal the unprocessed image
                // for one frame while its replacement preview is being built.
                if paint_document.geometry.canvas.is_some()
                    || paint_document.geometry.page.is_some()
                    || (paint_document.geometry.angle != 0
                        && !paint_document.annotations.is_empty())
                    || (paint_document.geometry.has_cutouts()
                        || paint_document.geometry.effects.active())
                    || paint_document
                        .annotations
                        .iter()
                        .any(|annotation| annotation.visible() && annotation.needs_composite())
                {
                    let image = if self.moving_area_pixels(document) || self.gesture.is_some() {
                        let frame_size = stable_frame
                            .as_ref()
                            .map_or(paint_rect.size(), |(_, bounds)| bounds.size());
                        preview.drag_texture(ui.ctx(), paint_document, frame_size)
                    } else {
                        preview.continuous_texture(ui.ctx(), paint_document)
                    };
                    match image {
                        Ok(Some(texture)) => {
                            if let Some([r, g, b]) = self.tool_preferences.backdrop {
                                painter.rect_filled(paint_rect, 0, Color32::from_rgb(r, g, b));
                            } else {
                                paint_checkerboard_at(&painter, paint_rect, rect.min);
                            }
                            render::paint_image_geometry(
                                &painter,
                                texture.id(),
                                original_size(paint_document),
                                presentation,
                                paint_rect,
                            );
                        }
                        result => {
                            painter.rect_filled(
                                paint_rect,
                                0,
                                crate::appearance::palette(ui.ctx()).navy,
                            );
                            let status = match result {
                                Ok(None) => "Updating image preview…".to_owned(),
                                Err(error) => format!("Image preview unavailable: {error}"),
                                Ok(Some(_)) => unreachable!(),
                            };
                            painter.text(
                                paint_rect.intersect(ui.clip_rect()).center(),
                                egui::Align2::CENTER_CENTER,
                                status,
                                egui::FontId::proportional(14.0),
                                Color32::from_gray(220),
                            );
                        }
                    }
                } else {
                    // Undoing the last composited edit can leave a large drag texture alive.
                    preview.clear();
                    if let Some([r, g, b]) = self.tool_preferences.backdrop {
                        painter.rect_filled(paint_rect, 0, Color32::from_rgb(r, g, b));
                    } else {
                        paint_checkerboard_at(&painter, paint_rect, rect.min);
                    }
                    render::paint_image_geometry(
                        &painter,
                        texture.id(),
                        original_size(paint_document),
                        presentation,
                        paint_rect,
                    );
                    render::paint_document_annotations(&painter, paint_document, rect.min, scale);
                }
                if expansion.is_some() {
                    painter.rect_stroke(
                        paint_rect,
                        0,
                        Stroke::new(1_f32, crate::appearance::palette(ui.ctx()).accent),
                        StrokeKind::Inside,
                    );
                }
                let selection_clip = if expansion.is_some() || self.moving_area_pixels(document) {
                    ui.clip_rect()
                } else {
                    rect.expand(7.).intersect(ui.clip_rect())
                };
                let selection_painter = ui.painter().with_clip_rect(selection_clip);
                if live_fit {
                    self.paint_area(
                        &selection_painter,
                        display_document,
                        paint_rect.min,
                        display_scale,
                    );
                } else {
                    self.paint_area(&selection_painter, document, rect.min, scale);
                }
                if self.tool == Tool::Area && !self.region_vertices.is_empty() {
                    self.paint_vertices(
                        &selection_painter,
                        rect.min,
                        scale,
                        document,
                        response.hover_pos(),
                    );
                }
                if let Some(crop) = &self.crop {
                    paint_crop(&painter, crop.rect, document, rect, scale);
                }
                if !(matches!(
                    self.tool,
                    Tool::Crop
                        | Tool::Eraser
                        | Tool::Fill
                        | Tool::StyleBrush
                        | Tool::Measure
                        | Tool::ColorInspector
                ) || (self.tool == Tool::Area
                    && self.additional.is_empty()
                    && self.area_bounds(document).is_some()))
                    && self.can_edit_selection(document)
                    && self.text_dialog.is_none()
                    && self
                        .selected_indices(document)
                        .iter()
                        .all(|&i| document.annotations[i].visible())
                {
                    let indices = self.selected_indices(document);
                    if indices.len() > 1 {
                        paint_many(
                            &painter,
                            display_document,
                            &indices,
                            paint_rect.min,
                            display_scale,
                            ui.visuals().selection.bg_fill,
                        );
                    } else if let Some(annotation) =
                        self.selected.and_then(|i| document.annotations.get(i))
                    {
                        paint_selection(
                            &selection_painter,
                            annotation,
                            display_document,
                            paint_rect.min,
                            display_scale,
                        );
                    }
                }
                if let Some(Gesture {
                    kind: GestureKind::Marquee { current, .. },
                    origin,
                    ..
                }) = &self.gesture
                {
                    let bounds = mapped_bounds(
                        Rect::from_two_pos(point(*origin), point(*current)),
                        document,
                    );
                    let screen = Rect::from_min_max(
                        rect.min + bounds.min.to_vec2() * scale,
                        rect.min + bounds.max.to_vec2() * scale,
                    );
                    painter.rect(
                        screen,
                        0,
                        ui.visuals().selection.bg_fill.gamma_multiply(0.12),
                        Stroke::new(1.2_f32, ui.visuals().selection.stroke.color),
                        StrokeKind::Inside,
                    );
                }
                if expansion.is_none() {
                    self.paint_snap_guides(&painter, rect, scale);
                }
                if (ui.is_enabled() && !canvas_resizing)
                    && let Some(source) = response.dnd_hover_payload::<crate::stamps::StampSource>()
                    && let Some(position) = ui.input(|i| i.pointer.interact_pos())
                    && let Ok(texture) = crate::stamps::texture(ui.ctx(), &source)
                {
                    let image = texture.size_vec2();
                    let size = image * (self.stamps.size / image.max_elem());
                    let center = object_point(position, rect, scale, document);
                    let bounds =
                        mapped_bounds(Rect::from_center_size(point(center), size), document);
                    let screen = Rect::from_min_max(
                        rect.min + bounds.min.to_vec2() * scale,
                        rect.min + bounds.max.to_vec2() * scale,
                    );
                    ui.painter().image(
                        texture.id(),
                        screen,
                        Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
                        Color32::from_white_alpha(170),
                    );
                    ui.painter().rect_stroke(
                        screen.expand(3.),
                        3.,
                        Stroke::new(1_f32, crate::appearance::palette(ui.ctx()).accent),
                        StrokeKind::Inside,
                    );
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Copy);
                }

                if response.hovered() {
                    if self.tool == Tool::Eraser
                        && let Some(position) = response.hover_pos()
                    {
                        let source = image_point(position, rect, scale, document);
                        let bounds = mapped_bounds(
                            Rect::from_center_size(
                                point(source),
                                Vec2::splat(self.eraser_diameter),
                            ),
                            document,
                        );
                        let center = rect.min + bounds.center().to_vec2() * scale;
                        let radii = bounds.size() * scale * 0.5;
                        painter.add(egui::Shape::ellipse_stroke(
                            center,
                            radii,
                            Stroke::new(3.0_f32, Color32::BLACK),
                        ));
                        painter.add(egui::Shape::ellipse_stroke(
                            center,
                            radii,
                            Stroke::new(1.5_f32, Color32::WHITE),
                        ));
                    }
                    let cursor = response
                        .hover_pos()
                        .map_or(CursorIcon::Default, |position| {
                            let alternate = ui.input(|i| i.modifiers.alt);
                            if alternate && self.draws_objects() && self.gesture.is_none() {
                                return CursorIcon::Crosshair;
                            }
                            self.canvas_cursor(
                                object_point(position, rect, scale, document),
                                scale,
                                document,
                            )
                        });
                    response.clone().on_hover_cursor(cursor);
                } else if canvas_input
                    && let Some(position) = ui.input(|i| i.pointer.hover_pos())
                    && in_selection_padding(position)
                    && ui.ctx().layer_id_at(position) == Some(ui.layer_id())
                {
                    ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                }
                if self.area_drag.is_some()
                    && let Some(position) = ui.input(|i| i.pointer.interact_pos())
                {
                    ui.ctx().set_cursor_icon(
                        self.area_cursor(image_point(position, rect, scale, document), document),
                    );
                }
                if let Some(cursor) = self.active_gesture_cursor(document) {
                    ui.ctx().set_cursor_icon(cursor);
                }
                self.paint_precision_overlay(ui, rect, scale, document);
                if response.secondary_clicked() {
                    self.canvas_context_point = response
                        .interact_pointer_pos()
                        .map(|pos| (object_point(pos, rect, scale, document), scale));
                    if let Some((at, zoom)) = self.canvas_context_point {
                        self.target_canvas_menu(document, history, at, zoom);
                    }
                }
                if !canvas_resizing {
                    let context_menu = egui::Popup::context_menu(&response)
                        .align(egui::RectAlign::BOTTOM_START)
                        .align_alternatives(&[
                            egui::RectAlign::BOTTOM_END,
                            egui::RectAlign::TOP_START,
                            egui::RectAlign::TOP_END,
                        ])
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                        .show(|ui| {
                            self.canvas_menu(ui, document, history, self.canvas_context_point);
                        });
                    // Both shortcuts are foreground windows. Keep them from
                    // appearing on top of a newly targeted object's menu.
                    if context_menu.is_none() {
                        self.region_scope_bar(ui, document, rect.min, scale);
                        self.floating_properties(
                            ui,
                            document,
                            history,
                            rect.min,
                            scale,
                            ui.clip_rect(),
                        );
                    }
                }
                if !self.precision_active() {
                    self.paint_canvas_handles(ui, document, paint_rect);
                }
                // Paint after the handles so their resize cursors take priority.
                // A fill or autosave temporarily disables input. Keep the bucket
                // painted even while egui reports a disabled response as unhovered.
                if self.tool == Tool::Fill
                    && !self.precision_active()
                    && !self.has_dialog()
                    && ui.opacity() == 1.
                    && !egui::Popup::is_any_open(ui.ctx())
                    && response.contains_pointer()
                    && (response.hovered() || !ui.input(|i| i.pointer.any_down()))
                    && let Some(position) = ui.input(|i| i.pointer.hover_pos())
                    && ui.ctx().output(|o| o.cursor_icon) == CursorIcon::Default
                {
                    ui.ctx().set_cursor_icon(CursorIcon::None);
                    self.paint_fill_cursor(ui.ctx(), position);
                }
            });
        self.resize_feedback_ui(ui, feedback_bounds);
    }

    fn active_gesture_cursor(&self, document: &Document) -> Option<CursorIcon> {
        self.gesture.as_ref().map(|g| match g.kind {
            GestureKind::Move(_) | GestureKind::MoveMany(_) => CursorIcon::Grabbing,
            GestureKind::Resize(index, handle) => {
                object_handle_cursor(handle, document.annotations.get(index), document)
            }
            GestureKind::ResizeMany(_, handle) => handle_cursor(handle, document),
            GestureKind::Draw(_) | GestureKind::Marquee { .. } | GestureKind::Erase { .. } => {
                CursorIcon::Crosshair
            }
        })
    }

    fn canvas_cursor(&self, at: Point, scale: f32, document: &Document) -> CursorIcon {
        if self.precision_active() {
            return CursorIcon::Crosshair;
        }
        if let Some(cursor) = self.active_gesture_cursor(document) {
            return cursor;
        }
        if self.tool == Tool::Area {
            return self.area_cursor(at, document);
        }
        if self.tool == Tool::Fill {
            // Hide the system cursor only when we actually paint the bucket.
            return CursorIcon::Default;
        }
        if self.tool != Tool::Select && !self.draws_objects() {
            return CursorIcon::Crosshair;
        }
        if let Some(handle) = self.selected_handle(at, scale, document) {
            let object = self
                .selected
                .filter(|_| self.selected_indices(document).len() == 1)
                .and_then(|i| document.annotations.get(i));
            return object_handle_cursor(handle, object, document);
        }
        let hit = hit_document_annotation(document, at, scale);
        if self.draws_objects() {
            if hit.is_some_and(|i| self.selected_indices(document).contains(&i))
                && self.can_edit_selection(document)
            {
                CursorIcon::Grab
            } else {
                CursorIcon::Crosshair
            }
        } else if hit.is_some_and(|i| annotation_layers::editable(document, &[i])) {
            CursorIcon::Grab
        } else {
            CursorIcon::Default
        }
    }

    fn new_annotation(&self, kind: AnnotationKind, point: Point) -> Annotation {
        Annotation {
            kind,
            start: point,
            end: point,
            color: self.color,
            stroke_width: self.stroke_width,
            fill: self.fill
                || matches!(
                    kind,
                    AnnotationKind::Step | AnnotationKind::Callout | AnnotationKind::Highlighter
                ),
            text: if kind == AnnotationKind::Freehand {
                String::new()
            } else if kind == AnnotationKind::Callout {
                self.callout_text.clone()
            } else {
                self.text.clone()
            },
            font_size: self.font_size,
            effect_size: self.effect_size,
            step_number: self.step_number,
            tail: (kind == AnnotationKind::Callout).then_some(point),
            text_color: self.text_color,
            group_id: None,
            layer: Default::default(),
            group_layer: Default::default(),
            area_source: None,
            area_mask: Vec::new(),
            stamp: None,
            fill_region: None,
            fill_edge: 0,
            shape_angle: 0,
            view_3d: crate::shape_3d::View {
                projected: kind.is_3d(),
                ..Default::default()
            },
            shape_fill: self.shape_fill.filter(|_| kind.is_shape()),
            text_runs: Vec::new(),
            text_style: {
                let mut style = self.text_style.clone();
                if kind != AnnotationKind::Text {
                    style.path = None;
                }
                style
            },
            callout_style: if kind == AnnotationKind::Callout {
                self.callout_style
            } else {
                Default::default()
            },
            pixel_mask: None,
            arrow: if kind == AnnotationKind::Arrow {
                crate::arrow_style::ArrowStyle {
                    curve: None,
                    connection: None,
                    ..self.arrow.clone()
                }
            } else if kind.is_shape() {
                crate::arrow_style::ArrowStyle {
                    pattern: self.arrow.pattern,
                    ..Default::default()
                }
            } else {
                Default::default()
            },
            studio: if kind.is_studio() {
                self.studio.clone()
            } else {
                Default::default()
            },
            local_adjustment: Default::default(),
            points: if kind == AnnotationKind::Freehand {
                vec![point]
            } else {
                Vec::new()
            },
        }
    }

    #[cfg(test)]
    pub(crate) fn use_object_selection(&mut self) {
        self.activate_tool(Tool::Select);
    }

    #[cfg(test)]
    fn begin_gesture(&mut self, point: Point, scale: f32, document: &mut Document) {
        if self.tool == Tool::Select {
            self.begin_selection_gesture(point, scale, document, false, false);
        } else {
            self.begin_tool_gesture(point, document);
        }
    }

    fn draws_objects(&self) -> bool {
        !self.precision_active() && self.tool.draws_annotation()
    }

    fn begin_tool_gesture(&mut self, point: Point, document: &mut Document) {
        if self.tool == Tool::Pen
            && (document.annotations.len() >= crate::document::MAX_ANNOTATIONS
                || stroke_point_count(document) >= crate::document::MAX_TOTAL_STROKE_POINTS)
        {
            self.image_error = Some(
                "The project has reached its drawing limit. Remove a stroke before drawing more."
                    .into(),
            );
            return;
        }
        self.image_error = None;
        if self.selected.is_some()
            && let Some(kind) = self.tool.kind()
        {
            self.restore_appearance(kind);
        }
        if self.tool.places_on_click() {
            self.clear_selection();
            return;
        }
        let before = document.edit_state();
        let kind = if self.tool == Tool::Eraser {
            self.clear_selection();
            Some(GestureKind::Erase { last: point })
        } else if let Some(kind) = self.tool.kind() {
            let index = document.annotations.len();
            document.annotations.push(self.new_annotation(kind, point));
            self.clear_selection();
            Some(GestureKind::Draw(index))
        } else {
            None
        };
        self.gesture = kind.map(|kind| Gesture {
            kind,
            before,
            origin: point,
            preview_geometry: None,
        });
        if self.tool == Tool::Eraser {
            self.update_gesture(point, document);
        }
    }

    fn update_gesture(&mut self, point: Point, document: &mut Document) {
        let total_points = stroke_point_count(document);
        let Some(gesture) = &mut self.gesture else {
            return;
        };
        let editing = match &gesture.kind {
            GestureKind::Move(i) | GestureKind::Resize(i, _) => vec![*i],
            GestureKind::MoveMany(indices) | GestureKind::ResizeMany(indices, _) => indices.clone(),
            _ => Vec::new(),
        };
        if !editing.is_empty() && !annotation_layers::editable(document, &editing) {
            return;
        }
        match &mut gesture.kind {
            GestureKind::MoveMany(indices) => {
                let delta = Vec2::new(point.x - gesture.origin.x, point.y - gesture.origin.y);
                move_selection(document, &gesture.before.annotations, indices, delta);
                return;
            }
            GestureKind::ResizeMany(indices, handle) => {
                if let Err(error) =
                    resize_selection(document, &gesture.before, indices, *handle, point)
                {
                    self.image_error = Some(error);
                }
                return;
            }
            GestureKind::Marquee { current, initial } => {
                *current = point;
                let rect = Rect::from_two_pos(
                    Pos2::new(gesture.origin.x, gesture.origin.y),
                    Pos2::new(point.x, point.y),
                );
                let mut indices = initial.clone();
                if rect.width().max(rect.height()) > 1.0 {
                    indices.extend(
                        document
                            .annotations
                            .iter()
                            .enumerate()
                            .filter_map(|(i, a)| {
                                (a.visible()
                                    && !a.locked()
                                    && rect.contains_rect(render::annotation_bounds(a)))
                                .then_some(i)
                            }),
                    );
                }
                let indices = expand_groups(&indices, document);
                self.set_selection(indices, document);
                return;
            }
            _ => {}
        }
        match gesture.kind {
            GestureKind::MoveMany(_)
            | GestureKind::ResizeMany(_, _)
            | GestureKind::Marquee { .. } => unreachable!(),
            GestureKind::Draw(index) => {
                if let Some(annotation) = document.annotations.get_mut(index) {
                    if annotation.kind == AnnotationKind::Freehand {
                        let previous = annotation.points.last().copied().unwrap_or(point);
                        if ((previous.x - point.x).powi(2) + (previous.y - point.y).powi(2))
                            < 0.0625
                        {
                            return;
                        }
                        if annotation.points.len() >= crate::document::MAX_STROKE_POINTS
                            || total_points >= crate::document::MAX_TOTAL_STROKE_POINTS
                        {
                            self.image_error = Some("Drawing limit reached. This stroke is kept up to the limit; release the pointer to finish it.".into());
                            return;
                        }
                        annotation.points.push(point);
                        annotation.start.x = annotation.start.x.min(point.x);
                        annotation.start.y = annotation.start.y.min(point.y);
                        annotation.end.x = annotation.end.x.max(point.x);
                        annotation.end.y = annotation.end.y.max(point.y);
                        return;
                    }
                    annotation.end = point;
                    if annotation.kind == AnnotationKind::Callout {
                        annotation.tail = Some(default_callout_tail(
                            annotation,
                            Vec2::new(
                                document.image.width() as f32,
                                document.image.height() as f32,
                            ),
                        ));
                    }
                }
            }
            GestureKind::Move(index) => {
                if let (Some(original), Some(annotation)) = (
                    gesture.before.annotations.get(index),
                    document.annotations.get_mut(index),
                ) {
                    *annotation = offset_annotation(
                        original,
                        Vec2::new(point.x - gesture.origin.x, point.y - gesture.origin.y),
                    );
                }
            }
            GestureKind::Resize(index, handle) => {
                if let (Some(original), Some(annotation)) = (
                    gesture.before.annotations.get(index),
                    document.annotations.get_mut(index),
                ) {
                    // Clicking within a handle's hit target is selection, not
                    // an edit. Keep the grab offset during the subsequent drag.
                    let delta = Vec2::new(point.x - gesture.origin.x, point.y - gesture.origin.y);
                    *annotation = if delta == Vec2::ZERO {
                        original.clone()
                    } else {
                        let anchor = handles(original)
                            .into_iter()
                            .find(|(candidate, _)| *candidate == handle)
                            .map_or(Pos2::new(gesture.origin.x, gesture.origin.y), |(_, p)| p);
                        resized(original, handle, from_pos(anchor + delta))
                    };
                    if annotation.kind == AnnotationKind::Step {
                        let bounds = interaction_bounds(annotation);
                        let bounds = step_bounds(from_pos(bounds.center()), bounds.width());
                        annotation.start = from_pos(bounds.min);
                        annotation.end = from_pos(bounds.max);
                    }
                }
            }
            GestureKind::Erase { ref mut last } => {
                match freehand::erase(&document.annotations, *last, point, self.eraser_diameter) {
                    Ok(Some(annotations)) => document.annotations = annotations,
                    Ok(None) => {}
                    Err(message) => self.image_error = Some(message.into()),
                }
                *last = point;
            }
        }
        crate::connectors::sync(document);
    }

    fn keyboard(&mut self, ui: &mut egui::Ui, document: &mut Document, history: &mut EditHistory) {
        if !self.locked_reference
            && ui.input_mut(|i| {
                i.consume_key(
                    Modifiers {
                        shift: true,
                        ..Modifiers::COMMAND
                    },
                    Key::R,
                )
            })
        {
            self.open_resize(document, history);
            return;
        }
        if matches!(self.tool, Tool::Area | Tool::Wand) && self.area_keyboard(ui, document, history)
        {
            return;
        }
        self.clipboard_events(ui, document, history);
        if !egui::Popup::is_any_open(ui.ctx()) {
            self.history_shortcuts(ui, document, history);
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if let Some(gesture) = self.gesture.take() {
                self.snap_targets = None;
                self.snap_guides.clear();
                document.annotations = gesture.before.annotations;
                document.geometry = gesture.before.geometry;
            }
            self.deselect_pixels();
            self.cancel_image_tools();
            if self.tool != Tool::Select {
                self.tool = Tool::Area;
            }
        }
        if self.precision_active() {
            return;
        }
        if self.tool == Tool::Crop {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
                self.apply_crop(document, history);
            }
            return;
        }
        if self.gesture.is_some() {
            return;
        }
        if ui.input_mut(|i| {
            i.consume_key(
                Modifiers {
                    shift: true,
                    ..Modifiers::COMMAND
                },
                Key::G,
            )
        }) {
            self.ungroup_selection(document, history);
        } else if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::G)) {
            self.group_selection(document, history);
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::D)) {
            self.duplicate_selection(document, history);
        }
        if ui.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Delete)
                || i.consume_key(Modifiers::NONE, Key::Backspace)
        }) {
            self.delete(document, history);
        }
        let delta = ui.input_mut(|i| {
            let step = if i.modifiers.shift { 10.0 } else { 1.0 };
            let modifiers = if i.modifiers.shift {
                Modifiers::SHIFT
            } else {
                Modifiers::NONE
            };
            let mut delta = Vec2::ZERO;
            for (key, direction) in [
                (Key::ArrowLeft, Vec2::new(-1.0, 0.0)),
                (Key::ArrowRight, Vec2::new(1.0, 0.0)),
                (Key::ArrowUp, Vec2::new(0.0, -1.0)),
                (Key::ArrowDown, Vec2::new(0.0, 1.0)),
            ] {
                if i.consume_key(modifiers, key) {
                    delta += direction * step;
                }
            }
            delta
        });
        let indices = self.selected_indices(document);
        if delta != Vec2::ZERO && self.can_edit_selection(document) {
            let delta = source_delta(delta, document);
            let before = document.edit_state();
            move_selection(document, &before.annotations, &indices, delta);
            if let Err(error) = self.extend_for_annotations(document, &indices) {
                document.annotations = before.annotations;
                document.geometry = before.geometry;
                self.image_error = Some(error);
                return;
            }
            history.commit(before, document);
        }
    }

    fn select(&mut self, index: Option<usize>, document: &Document) {
        let had_selection = self.selected.is_some();
        self.layer_target = None;
        self.additional.clear();
        if self.selected != index
            || index
                .and_then(|i| document.annotations.get(i))
                .is_some_and(|a| {
                    matches!(a.kind, AnnotationKind::Text | AnnotationKind::Callout)
                        && a.text != self.text
                })
        {
            // Each text object needs its own input undo state; a previous object's
            // text must never reappear when Command/Ctrl+Z is used in this field.
            self.text_editor_generation = self.text_editor_generation.wrapping_add(1);
        }
        self.selected = index;
        if let Some(annotation) = index.and_then(|i| document.annotations.get(i)) {
            self.region_vertices.clear();
            if !annotation.kind.needs_composite() || annotation.kind.is_studio() {
                self.area = None;
                self.area_mask.clear();
                self.pixel_mask = None;
            }
            self.studio = annotation.studio.clone();
            if annotation.kind.is_shape() {
                self.shapes_3d = annotation.kind.is_3d();
            }
            self.color = annotation.color;
            self.stroke_width = annotation.stroke_width;
            self.arrow = annotation.arrow.clone();
            self.fill = annotation.fill;
            self.shape_fill = annotation.shape_fill;
            self.text.clone_from(&annotation.text);
            self.font_size = annotation.font_size;
            self.text_style = annotation.text_style.clone();
            self.callout_style = annotation.callout_style;
            self.sync_stamp_selection(annotation);
            self.sync_fill_selection(annotation);
            self.effect_size = annotation.effect_size;
            self.step_number = annotation.step_number;
            if annotation.kind == AnnotationKind::Step {
                self.step_diameter = interaction_bounds(annotation).width().max(1.0);
            }
            self.text_color = annotation.text_color;
            self.remember_text_content(annotation.kind);
        } else if had_selection && let Some(kind) = self.tool.kind() {
            self.restore_appearance(kind);
            if kind == AnnotationKind::Fill {
                self.restore_fill_preferences();
            }
        }
    }

    fn reconcile_selection(&mut self, document: &Document) {
        let indices = self.selected_indices(document);
        self.set_selection(indices, document);
    }

    fn delete(&mut self, document: &mut Document, history: &mut EditHistory) {
        let indices = self.selected_indices(document);
        if !annotation_layers::editable(document, &indices) {
            return;
        }
        let before = document.edit_state();
        for &index in indices.iter().rev() {
            document.annotations.remove(index);
        }
        self.deselect_pixels();
        crate::connectors::sync(document);
        history.commit(before, document);
        self.focus_canvas = true;
    }

    fn reorder(&mut self, document: &mut Document, history: &mut EditHistory, forward: bool) {
        let indices = self.selected_indices(document);
        if !annotation_layers::editable(document, &indices) {
            return;
        }
        let before = document.edit_state();
        let mut selected = vec![false; document.annotations.len()];
        for i in indices {
            selected[i] = true;
        }
        if forward {
            for i in (0..document.annotations.len().saturating_sub(1)).rev() {
                if selected[i] && !selected[i + 1] {
                    document.annotations.swap(i, i + 1);
                    selected.swap(i, i + 1);
                }
            }
        } else {
            for i in 1..document.annotations.len() {
                if selected[i] && !selected[i - 1] {
                    document.annotations.swap(i, i - 1);
                    selected.swap(i, i - 1);
                }
            }
        }
        self.set_selection(
            selected
                .iter()
                .enumerate()
                .filter_map(|(i, &selected)| selected.then_some(i))
                .collect(),
            document,
        );
        history.commit(before, document);
        self.focus_canvas = true;
    }
}

fn next_step_number(document: &Document) -> Option<u32> {
    document
        .annotations
        .iter()
        .filter(|a| a.kind == AnnotationKind::Step)
        .map(|a| a.step_number)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .filter(|number| *number <= crate::document::MAX_STEP_NUMBER)
}

fn stroke_point_count(document: &Document) -> usize {
    document
        .annotations
        .iter()
        .map(|annotation| annotation.points.len())
        .sum()
}

fn step_bounds(center: Point, diameter: f32) -> Rect {
    Rect::from_center_size(point(center), Vec2::splat(diameter.max(1.0)))
}

fn default_callout_tail(annotation: &Annotation, image_size: Vec2) -> Point {
    let body = interaction_bounds(annotation);
    let center = body.center();
    // Prefer a lower-right pointer; if that edge has no room, use the side
    // with the largest available margin. A full-canvas bubble has no exterior.
    let reach = (body.width().min(body.height()) * 0.45).clamp(16.0, 80.0);
    let choices = [
        (
            image_size.y - body.bottom(),
            Pos2::new(
                (center.x + reach * 0.6).min(image_size.x),
                (body.bottom() + reach).min(image_size.y),
            ),
        ),
        (
            image_size.x - body.right(),
            Pos2::new((body.right() + reach).min(image_size.x), center.y),
        ),
        (
            body.top(),
            Pos2::new(center.x, (body.top() - reach).max(0.0)),
        ),
        (
            body.left(),
            Pos2::new((body.left() - reach).max(0.0), center.y),
        ),
    ];
    let tip = if choices[0].0 >= reach {
        choices[0].1
    } else {
        choices
            .into_iter()
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap()
            .1
    };
    from_pos(tip)
}

fn original_size(document: &Document) -> [u32; 2] {
    [document.image.width(), document.image.height()]
}

fn image_point(position: Pos2, rect: Rect, scale: f32, document: &Document) -> Point {
    let output = document.output_size();
    document.geometry.inverse_point(
        Point {
            x: ((position.x - rect.min.x) / scale).clamp(0.0, output[0] as f32),
            y: ((position.y - rect.min.y) / scale).clamp(0.0, output[1] as f32),
        },
        original_size(document),
    )
}

fn source_delta(delta: Vec2, document: &Document) -> Vec2 {
    let origin = document
        .geometry
        .inverse_point(Point { x: 0.0, y: 0.0 }, original_size(document));
    let end = document.geometry.inverse_point(
        Point {
            x: delta.x,
            y: delta.y,
        },
        original_size(document),
    );
    point(end) - point(origin)
}

fn output_point(at: Point, document: &Document) -> Pos2 {
    point(document.geometry.map_point(at, original_size(document)))
}

fn mapped_bounds(bounds: Rect, document: &Document) -> Rect {
    [
        bounds.left_top(),
        bounds.right_top(),
        bounds.left_bottom(),
        bounds.right_bottom(),
    ]
    .into_iter()
    .fold(Rect::NOTHING, |mut rect, p| {
        rect.extend_with(output_point(from_pos(p), document));
        rect
    })
}

fn hit_document_handle(
    annotation: &Annotation,
    at: Point,
    scale: f32,
    document: &Document,
) -> Option<Handle> {
    let at = output_point(at, document);
    handles(annotation)
        .into_iter()
        .map(|(handle, position)| {
            (
                handle,
                output_point(from_pos(position), document).distance(at) * scale,
            )
        })
        .filter(|(_, distance)| *distance <= 8.)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(handle, _)| handle)
}

fn hit_document_annotation(document: &Document, at: Point, scale: f32) -> Option<usize> {
    visible_annotation_hits(document, at, scale, false).next()
}

fn visible_annotation_hits(
    document: &Document,
    at: Point,
    scale: f32,
    include_locked: bool,
) -> impl Iterator<Item = usize> + '_ {
    document
        .annotations
        .iter()
        .enumerate()
        .rev()
        .filter_map(move |(index, annotation)| {
            (annotation.visible()
                && (include_locked || !annotation.locked())
                && hits_transformed(annotation, at, scale, document))
            .then_some(index)
        })
}

fn hits_transformed(
    annotation: &Annotation,
    mut at: Point,
    scale: f32,
    document: &Document,
) -> bool {
    for edit in annotation.layer.region_edits.iter().rev() {
        let source = edit.bounds(annotation.start);
        let contains = |p: Pos2| {
            let uv = (p - source.min) / source.size();
            source.contains(p)
                && (edit.mask.is_empty() || crate::studio::polygon_contains(&edit.mask, uv.x, uv.y))
        };
        if edit.angle != 0 {
            let start = crate::rotation::Rotation::new(edit.angle)
                .inverse()
                .around(point(at), source.center());
            if contains(start) {
                at = from_pos(start);
            } else if contains(point(at)) {
                return false;
            }
            continue;
        }
        if let Some([dx, dy]) = edit.offset
            && contains(point(at) - egui::vec2(dx as f32, dy as f32))
        {
            at.x -= dx as f32;
            at.y -= dy as f32;
        } else if contains(point(at)) {
            return false;
        }
    }
    if annotation.kind == AnnotationKind::Freehand {
        let source = point(at);
        let output = output_point(at, document);
        let hits_segment = |a: Point, b: Point| {
            segment_distance(source, point(a), point(b)) <= annotation.stroke_width * 0.5
                || segment_distance(output, output_point(a, document), output_point(b, document))
                    <= 6.0 / scale
        };
        return match annotation.points.as_slice() {
            [] => false,
            [dot] => hits_segment(*dot, *dot),
            samples => samples
                .windows(2)
                .any(|pair| hits_segment(pair[0], pair[1])),
        };
    }
    if annotation.kind != AnnotationKind::Fill && !annotation.area_mask.is_empty() {
        let r = interaction_bounds(annotation);
        return crate::shapes::contains(
            &annotation
                .area_mask
                .iter()
                .map(|p| r.min + egui::vec2(p.x, p.y) * r.size())
                .collect::<Vec<_>>(),
            point(at),
        );
    }
    let source_at = point(at);
    if annotation.shape_angle != 0 && annotation.kind.is_shape() {
        return hit_shape_path(annotation, source_at, scale, document);
    }
    let at = output_point(at, document);
    let bounds = mapped_bounds(interaction_bounds(annotation), document);
    let size = document.geometry.rotated_size(original_size(document));
    let output = document.output_size();
    let ratios = Vec2::new(
        output[0] as f32 / size[0] as f32,
        output[1] as f32 / size[1] as f32,
    );
    let tolerance = Vec2::splat(6.0 / scale).max(ratios * annotation.stroke_width * 0.5);
    match annotation.kind {
        AnnotationKind::Freehand => unreachable!("freehand tested above"),
        AnnotationKind::Fill => annotation.fill_region.as_ref().is_some_and(|r| {
            let p = (at - bounds.min) / bounds.size();
            r.contains(p.x, p.y)
        }),
        AnnotationKind::Stamp => bounds.contains(at),
        AnnotationKind::Text => bounds.expand(2.0 / scale).contains(at),
        AnnotationKind::Magnify => {
            bounds.expand(2. / scale).contains(at)
                || (annotation.studio.linked
                    && mapped_bounds(crate::studio::source_rect(annotation), document)
                        .expand(4. / scale)
                        .contains(at))
        }
        AnnotationKind::Blur
        | AnnotationKind::Pixelate
        | AnnotationKind::LocalAdjust
        | AnnotationKind::Spotlight
        | AnnotationKind::Simplify
        | AnnotationKind::Highlighter
        | AnnotationKind::MoveArea
        | AnnotationKind::DeleteArea => bounds.expand(2.0 / scale).contains(at),
        AnnotationKind::Callout => crate::callout_style::parts(annotation)
            .iter()
            .any(|outline| {
                crate::shapes::contains(outline, source_at)
                    || outline
                        .iter()
                        .copied()
                        .zip(outline.iter().copied().cycle().skip(1))
                        .any(|(a, b)| {
                            segment_distance(
                                at,
                                output_point(from_pos(a), document),
                                output_point(from_pos(b), document),
                            ) <= 2.0 / scale
                        })
            }),
        AnnotationKind::Arrow => {
            let turn = crate::arrow_style::to_image(annotation);
            let project = |p| output_point(from_pos(turn(p)), document);
            let start = project(point(annotation.start));
            let end = project(point(annotation.end));
            let perpendicular = Vec2::new(-(end - start).y, (end - start).x).normalized();
            // The effective stroke width depends on the segment's screen normal.
            let stroke_scale = 1.0
                / Vec2::new(perpendicular.x / ratios.x, perpendicular.y / ratios.y)
                    .length()
                    .max(f32::EPSILON);
            let threshold = (6.0 / scale).max(annotation.stroke_width * stroke_scale * 0.5);
            (annotation.arrow.curve.is_none()
                && !annotation.arrow.elbow
                && segment_distance(at, start, end) <= threshold)
                || crate::arrow_style::parts(annotation).iter().any(|part| {
                    let points: Vec<_> = part.points.iter().copied().map(project).collect();
                    (part.filled
                        && points.len() >= 3
                        && (1..points.len() - 1)
                            .any(|i| inside_triangle(at, [points[0], points[i], points[i + 1]])))
                        || points
                            .windows(2)
                            .any(|p| segment_distance(at, p[0], p[1]) <= threshold)
                })
        }
        AnnotationKind::RoundedRectangle
        | AnnotationKind::Triangle
        | AnnotationKind::Diamond
        | AnnotationKind::Pentagon
        | AnnotationKind::Hexagon
        | AnnotationKind::Star
        | AnnotationKind::Cross
        | AnnotationKind::Parallelogram
        | AnnotationKind::Cylinder
        | AnnotationKind::Prism
        | AnnotationKind::Cone
        | AnnotationKind::Sphere
        | AnnotationKind::HexagonalPrism
        | AnnotationKind::Torus
        | AnnotationKind::Tetrahedron => hit_shape_path(annotation, source_at, scale, document),
        AnnotationKind::Rectangle => {
            bounds.expand2(tolerance).contains(at)
                && (annotation.fill
                    || !bounds.shrink2(tolerance).is_positive()
                    || !bounds.shrink2(tolerance).contains(at))
        }
        AnnotationKind::Ellipse | AnnotationKind::Step => {
            let radii = bounds.size() * 0.5;
            if radii.x <= 0.0 || radii.y <= 0.0 {
                return false;
            }
            let offset = at - bounds.center();
            let norm = Vec2::new(offset.x / radii.x, offset.y / radii.y).length();
            if (annotation.fill || annotation.kind == AnnotationKind::Step) && norm <= 1.0 {
                return true;
            }
            let outer = radii + tolerance;
            let inner = radii - tolerance;
            let within_outer = Vec2::new(offset.x / outer.x, offset.y / outer.y).length_sq() <= 1.0;
            within_outer
                && (inner.x <= 0.0
                    || inner.y <= 0.0
                    || Vec2::new(offset.x / inner.x, offset.y / inner.y).length_sq() >= 1.0)
        }
    }
}

// Work in shape coordinates for fill tests, and in display coordinates for
// the grab tolerance. The canvas can have its own rotation and aspect ratio.
fn hit_shape_path(a: &Annotation, at: Pos2, scale: f32, document: &Document) -> bool {
    let rect = interaction_bounds(a);
    let rot = crate::rotation::Rotation::new(a.shape_angle);
    let local = rot.inverse().around(at, rect.center());
    if !a.view_3d.flat() {
        let factor = output_point(a.start, document).distance(output_point(a.end, document))
            / rect.size().length().max(1.);
        return crate::shape_3d::hit(
            a,
            rect,
            local,
            (a.stroke_width * 0.5).max(6. / (factor * scale).max(0.001)),
        );
    }
    let project = |p| output_point(from_pos(rot.around(p, rect.center())), document);
    let display = output_point(from_pos(at), document);
    let near = |p, q| {
        segment_distance(local, p, q) <= a.stroke_width * 0.5
            || segment_distance(display, project(p), project(q)) <= 6.0 / scale
    };
    let points = crate::shapes::outline(a.kind, rect);
    (a.fill
        && crate::shapes::contains(&points, local)
        && (a.kind != AnnotationKind::Torus
            || !crate::shapes::contains(&crate::shapes::torus_hole(rect), local)))
        || points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .any(|(&p, &q)| near(p, q))
        || crate::shapes::details(a.kind, rect)
            .iter()
            .any(|path| path.windows(2).any(|pair| near(pair[0], pair[1])))
}

fn object_handle_cursor(
    handle: Handle,
    object: Option<&Annotation>,
    document: &Document,
) -> CursorIcon {
    let Some(a) = object.filter(|a| a.shape_angle != 0) else {
        return handle_cursor(handle, document);
    };
    let axis = match handle {
        Handle::Left | Handle::Right => Vec2::X,
        Handle::Top | Handle::Bottom => Vec2::Y,
        Handle::TopLeft | Handle::BottomRight => Vec2::splat(1.),
        Handle::TopRight | Handle::BottomLeft => Vec2::new(1., -1.),
        _ => return handle_cursor(handle, document),
    };
    let center = interaction_bounds(a).center();
    let step = crate::rotation::Rotation::new(a.shape_angle).vector(axis);
    let delta =
        output_point(from_pos(center + step), document) - output_point(from_pos(center), document);
    match ((delta.angle() / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(4) {
        0 => CursorIcon::ResizeHorizontal,
        1 => CursorIcon::ResizeNwSe,
        2 => CursorIcon::ResizeVertical,
        _ => CursorIcon::ResizeNeSw,
    }
}

fn handle_cursor(handle: Handle, document: &Document) -> CursorIcon {
    if matches!(
        handle,
        Handle::CalloutTail
            | Handle::MagnifySource
            | Handle::ArrowStart
            | Handle::ArrowEnd
            | Handle::ArrowBend
            | Handle::ArrowCurvePoint(_)
    ) {
        return CursorIcon::Move;
    }
    let reverse = !document.geometry.quarter_turns.is_multiple_of(2);
    if matches!(
        handle,
        Handle::Left | Handle::Right | Handle::Top | Handle::Bottom
    ) {
        let horizontal = matches!(handle, Handle::Left | Handle::Right) ^ reverse;
        return if horizontal {
            CursorIcon::ResizeHorizontal
        } else {
            CursorIcon::ResizeVertical
        };
    }
    let rising = matches!(handle, Handle::TopRight | Handle::BottomLeft);
    if rising ^ reverse {
        CursorIcon::ResizeNeSw
    } else {
        CursorIcon::ResizeNwSe
    }
}

fn crop_between(start: Point, end: Point, document: &Document) -> CropRect {
    let original = original_size(document);
    let x = start
        .x
        .min(end.x)
        .floor()
        .clamp(0.0, original[0].saturating_sub(1) as f32) as u32;
    let y = start
        .y
        .min(end.y)
        .floor()
        .clamp(0.0, original[1].saturating_sub(1) as f32) as u32;
    let right = start
        .x
        .max(end.x)
        .ceil()
        .clamp((x + 1) as f32, original[0] as f32) as u32;
    let bottom = start
        .y
        .max(end.y)
        .ceil()
        .clamp((y + 1) as f32, original[1] as f32) as u32;
    CropRect {
        x,
        y,
        width: right - x,
        height: bottom - y,
    }
}

/// Keep the current pixel scale when tightening or restoring a crop.
fn with_crop(document: &Document, crop: Option<CropRect>) -> ImageGeometry {
    let original = original_size(document);
    let mut geometry = document.geometry;
    let old_size = geometry.rotated_size(original);
    geometry.crop = crop.filter(|crop| *crop != ImageGeometry::default().crop_rect(original));
    geometry.retain_rotation_scale(document.geometry, original);
    if let Some(output) = geometry.resize {
        let new_size = geometry.rotated_size(original);
        geometry.resize = Some([
            (output[0] as f64 * new_size[0] as f64 / old_size[0] as f64)
                .round()
                .max(1.0) as u32,
            (output[1] as f64 * new_size[1] as f64 / old_size[1] as f64)
                .round()
                .max(1.0) as u32,
        ]);
    }
    geometry
}

fn paint_crop(
    painter: &egui::Painter,
    crop: CropRect,
    document: &Document,
    rect: Rect,
    scale: f32,
) {
    let original = Rect::from_min_size(
        Pos2::new(crop.x as f32, crop.y as f32),
        Vec2::new(crop.width as f32, crop.height as f32),
    );
    let mapped = mapped_bounds(original, document);
    let selected = Rect::from_min_max(
        rect.min + mapped.min.to_vec2() * scale,
        rect.min + mapped.max.to_vec2() * scale,
    )
    .intersect(rect);
    let shade = Color32::from_black_alpha(135);
    for excluded in [
        Rect::from_min_max(rect.min, Pos2::new(rect.right(), selected.top())),
        Rect::from_min_max(Pos2::new(rect.left(), selected.bottom()), rect.max),
        Rect::from_min_max(
            Pos2::new(rect.left(), selected.top()),
            selected.left_bottom(),
        ),
        Rect::from_min_max(
            selected.right_top(),
            Pos2::new(rect.right(), selected.bottom()),
        ),
    ] {
        if excluded.is_positive() {
            painter.rect_filled(excluded, 0, shade);
        }
    }
    if selected.is_positive() {
        painter.rect_stroke(
            selected,
            0,
            Stroke::new(2.0_f32, Color32::WHITE),
            StrokeKind::Inside,
        );
        for fraction in [1.0 / 3.0, 2.0 / 3.0] {
            painter.line_segment(
                [
                    Pos2::new(
                        selected.left() + selected.width() * fraction,
                        selected.top(),
                    ),
                    Pos2::new(
                        selected.left() + selected.width() * fraction,
                        selected.bottom(),
                    ),
                ],
                Stroke::new(1.0_f32, Color32::from_white_alpha(115)),
            );
            painter.line_segment(
                [
                    Pos2::new(
                        selected.left(),
                        selected.top() + selected.height() * fraction,
                    ),
                    Pos2::new(
                        selected.right(),
                        selected.top() + selected.height() * fraction,
                    ),
                ],
                Stroke::new(1.0_f32, Color32::from_white_alpha(115)),
            );
        }
    }
}

fn paint_tool_icon(painter: &egui::Painter, center: Pos2, tool: Tool, color: Color32) {
    paint_tool_icon_sized(painter, center, tool, color, 21.);
}

fn paint_tool_icon_sized(
    painter: &egui::Painter,
    center: Pos2,
    tool: Tool,
    color: Color32,
    size: f32,
) {
    use crate::icon_style::{self, Family, Glyph};
    let glyph = match tool {
        Tool::Select => Some(Glyph::Select),
        Tool::Arrow => Some(Glyph::Arrow),
        Tool::Text => Some(Glyph::Text),
        Tool::Callout => Some(Glyph::Callout),
        Tool::Rectangle | Tool::Shape(_) => Some(Glyph::Shapes),
        Tool::Stamp => Some(Glyph::Stamp),
        Tool::Fill => Some(Glyph::Fill),
        Tool::Magnify => Some(Glyph::Magnify),
        _ => None,
    };
    if let Some(glyph) = glyph {
        icon_style::paint(painter, center, glyph, color, size);
        return;
    }
    let family = match tool {
        Tool::Highlighter | Tool::Step => Family::Amber,
        Tool::Blur | Tool::Pixelate | Tool::Spotlight => Family::Teal,
        Tool::Wand | Tool::Ellipse | Tool::Pen => Family::Violet,
        _ => Family::Cobalt,
    };
    let color = icon_style::color(painter.ctx(), color, family);
    let scale = size / 21.;
    let at = |x, y| center + Vec2::new(x, y) * scale;
    let inset = |x, y| at(x * 0.75, y * 0.75);
    let stroke = Stroke::new(icon_style::current(painter.ctx()).width() * scale, color);
    match tool {
        Tool::ConnectedArrow => {
            painter.line_segment([at(-8., 0.), at(8., 0.)], stroke);
            for dx in [-8., 8.] {
                painter.circle_stroke(at(dx, 0.), 3. * scale, stroke);
            }
        }
        Tool::Repair => crate::appearance::icon(painter, center, DialogIcon::Effects, color, size),
        Tool::ScreenshotText => {
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                "T",
                egui::FontId::proportional(20. * scale),
                color,
            );
        }
        Tool::Redact => {
            painter.rect_filled(Rect::from_min_max(at(-8., -3.), at(8., 3.)), 2., color);
        }
        Tool::StyleBrush | Tool::Measure | Tool::ColorInspector => {
            precision_tools::paint_icon(painter, center, tool, color, stroke, scale);
        }
        Tool::Wand => {
            painter.line_segment([at(-7., 7.), at(4., -4.)], Stroke::new(2. * scale, color));
            for (x, y) in [(-6., -6.), (7., -7.), (7., 3.)] {
                painter.line_segment([at(x - 2., y), at(x + 2., y)], stroke);
                painter.line_segment([at(x, y - 2.), at(x, y + 2.)], stroke);
            }
        }
        Tool::Spotlight => {
            painter.rect_filled(
                Rect::from_center_size(center, Vec2::new(20., 16.) * scale),
                3,
                color.gamma_multiply(0.3),
            );
            painter.circle_filled(center, 5. * scale, color);
            painter.circle_stroke(center, 8. * scale, stroke);
        }
        Tool::Simplify => {
            for (y, width) in [(-5., 18.), (0., 12.), (5., 15.)] {
                painter.rect_filled(
                    Rect::from_center_size(at((width - 18.) / 2., y), Vec2::new(width, 3.) * scale),
                    1,
                    color,
                );
            }
        }
        Tool::CutOut => {
            for y in [-6., 6.] {
                painter.line_segment([at(-9., y), at(9., y)], stroke);
            }
            painter.line(
                vec![
                    at(-9., 0.),
                    at(-4., -2.),
                    at(1., 2.),
                    at(6., -2.),
                    at(9., 0.),
                ],
                stroke,
            );
        }
        Tool::Pen => {
            painter.line(
                vec![
                    inset(-11., 7.),
                    inset(-6., -3.),
                    inset(-1., 4.),
                    inset(5., -8.),
                    inset(11., -4.),
                ],
                Stroke::new(2. * scale, color),
            );
        }
        Tool::Eraser => {
            let points = [(-11., 2.), (1., -10.), (11., 0.), (1., 10.), (-3., 10.)]
                .into_iter()
                .map(|(x, y)| inset(x, y))
                .collect();
            painter.add(egui::Shape::closed_line(points, stroke));
            painter.line_segment([inset(-5., -4.), inset(5., 6.)], stroke);
        }
        Tool::Area => {
            painter.rect_stroke(
                Rect::from_center_size(center, Vec2::new(18., 15.) * scale),
                0,
                stroke,
                StrokeKind::Inside,
            );
            for (x, y) in [(-9., -7.5), (9., 7.5)] {
                painter.rect_filled(
                    Rect::from_center_size(at(x, y), Vec2::splat(4. * scale)),
                    0,
                    color,
                );
            }
        }
        Tool::Crop => {
            for (start, end) in [
                (inset(-6., -11.), inset(-6., 6.)),
                (inset(-6., 6.), inset(11., 6.)),
                (inset(-11., -6.), inset(6., -6.)),
                (inset(6., -6.), inset(6., 11.)),
            ] {
                painter.line_segment([start, end], stroke);
            }
        }
        Tool::Ellipse => {
            painter.add(egui::Shape::ellipse_stroke(
                center,
                Vec2::new(11., 9.) * (0.75 * scale),
                stroke,
            ));
        }
        Tool::Step => {
            painter.circle_stroke(center, 7.5 * scale, stroke);
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                "1",
                egui::FontId::proportional(12. * scale),
                color,
            );
        }
        Tool::Highlighter => {
            let points = [(3., -11.), (11., -3.), (1., 7.), (-7., -1.)]
                .into_iter()
                .map(|(x, y)| inset(x, y))
                .collect();
            painter.add(egui::Shape::closed_line(points, stroke));
            painter.line_segment(
                [inset(-7., 0.), inset(-10., 5.)],
                Stroke::new(3. * scale, color),
            );
            painter.line_segment(
                [inset(-11., 10.), inset(11., 10.)],
                Stroke::new(2.25 * scale, color.gamma_multiply(0.5)),
            );
        }
        Tool::Blur => {
            for y in -1_i32..=1 {
                for x in -1_i32..=1 {
                    let strength = if x == 0 && y == 0 { 1.0 } else { 0.45 };
                    let position = inset(x as f32 * 7., y as f32 * 7.);
                    painter.circle_filled(
                        position,
                        3.4 * scale,
                        color.gamma_multiply(strength * 0.25),
                    );
                    painter.circle_filled(position, 2.25 * scale, color.gamma_multiply(strength));
                }
            }
        }
        Tool::Pixelate => {
            for y in 0..3 {
                for x in 0..3 {
                    let shade = [0.35, 0.7, 1.0][(x + y * 2) % 3];
                    painter.rect_filled(
                        Rect::from_min_size(
                            inset(x as f32 * 7. - 10., y as f32 * 7. - 10.),
                            Vec2::splat(4.5 * scale),
                        ),
                        0,
                        color.gamma_multiply(shade),
                    );
                }
            }
        }
        _ => unreachable!("icon rendered by the shared glyph painter"),
    }
}

fn point(value: Point) -> Pos2 {
    Pos2::new(value.x, value.y)
}
fn from_pos(value: Pos2) -> Point {
    Point {
        x: value.x,
        y: value.y,
    }
}

fn interaction_bounds(annotation: &Annotation) -> Rect {
    if matches!(
        annotation.kind,
        AnnotationKind::Text | AnnotationKind::Freehand
    ) {
        render::annotation_bounds(annotation)
    } else {
        Rect::from_two_pos(point(annotation.start), point(annotation.end))
    }
}

fn has_extent(annotation: &Annotation) -> bool {
    let delta = point(annotation.end) - point(annotation.start);
    match annotation.kind {
        AnnotationKind::Arrow => delta.length_sq() >= 4.0,
        AnnotationKind::Rectangle
        | AnnotationKind::Ellipse
        | AnnotationKind::RoundedRectangle
        | AnnotationKind::Triangle
        | AnnotationKind::Diamond
        | AnnotationKind::Pentagon
        | AnnotationKind::Hexagon
        | AnnotationKind::Star
        | AnnotationKind::Cross
        | AnnotationKind::Parallelogram
        | AnnotationKind::Cylinder
        | AnnotationKind::Prism
        | AnnotationKind::Cone
        | AnnotationKind::Sphere
        | AnnotationKind::HexagonalPrism
        | AnnotationKind::Torus
        | AnnotationKind::Tetrahedron
        | AnnotationKind::MoveArea
        | AnnotationKind::DeleteArea
        | AnnotationKind::Blur
        | AnnotationKind::Pixelate
        | AnnotationKind::LocalAdjust
        | AnnotationKind::Magnify
        | AnnotationKind::Spotlight
        | AnnotationKind::Simplify
        | AnnotationKind::Callout
        | AnnotationKind::Highlighter
        | AnnotationKind::Fill
        | AnnotationKind::Stamp
        | AnnotationKind::Step => delta.x.abs() >= 1.0 && delta.y.abs() >= 1.0,
        AnnotationKind::Text => true,
        AnnotationKind::Freehand => !annotation.points.is_empty(),
    }
}

fn handles(annotation: &Annotation) -> Vec<(Handle, Pos2)> {
    let bounds = interaction_bounds(annotation);
    match annotation.kind {
        AnnotationKind::Arrow => {
            let mut h = vec![
                (Handle::ArrowStart, point(annotation.start)),
                (Handle::ArrowEnd, point(annotation.end)),
                (
                    Handle::ArrowBend,
                    crate::arrow_style::curve_point(annotation, 0.5),
                ),
            ];
            if annotation.arrow.curve.is_some() && !annotation.arrow.elbow {
                h.extend(
                    ARROW_CURVE_PARAMETERS
                        .into_iter()
                        .enumerate()
                        .map(|(i, t)| {
                            (
                                Handle::ArrowCurvePoint(i),
                                crate::arrow_style::curve_point(annotation, t),
                            )
                        }),
                );
            }
            if annotation.shape_angle != 0 {
                let turn = crate::arrow_style::to_image(annotation);
                for (_, p) in &mut h {
                    *p = turn(*p);
                }
            }
            h
        }
        AnnotationKind::Text => vec![(Handle::TextSize, bounds.right_bottom())],
        _ => {
            let mut handles = Vec::with_capacity(9);
            if annotation.kind == AnnotationKind::Magnify && annotation.studio.linked {
                handles.push((
                    Handle::MagnifySource,
                    crate::studio::source_center(annotation),
                ));
            }
            if annotation.kind == AnnotationKind::Callout
                && annotation.callout_style.has_tail()
                && let Some(tail) = annotation.tail
            {
                handles.push((Handle::CalloutTail, point(tail)));
            }
            handles.extend([
                (Handle::TopLeft, bounds.left_top()),
                (Handle::TopRight, bounds.right_top()),
                (Handle::BottomLeft, bounds.left_bottom()),
                (Handle::BottomRight, bounds.right_bottom()),
            ]);
            // Numbered step markers retain their circular, uniform corner resize.
            if annotation.kind != AnnotationKind::Step {
                handles.extend([
                    (Handle::Left, bounds.left_center()),
                    (Handle::Right, bounds.right_center()),
                    (Handle::Top, bounds.center_top()),
                    (Handle::Bottom, bounds.center_bottom()),
                ]);
            }
            if annotation.shape_angle != 0 {
                let rot = crate::rotation::Rotation::new(annotation.shape_angle);
                for (_, position) in &mut handles {
                    *position = rot.around(*position, bounds.center());
                }
            }
            handles
        }
    }
}

fn segment_distance(at: Pos2, start: Pos2, end: Pos2) -> f32 {
    let direction = end - start;
    let length = direction.length_sq();
    if length <= f32::EPSILON {
        return at.distance(start);
    }
    let t = ((at - start).dot(direction) / length).clamp(0.0, 1.0);
    at.distance(start + direction * t)
}

fn inside_triangle(at: Pos2, vertices: [Pos2; 3]) -> bool {
    fn cross(a: Vec2, b: Vec2) -> f32 {
        a.x * b.y - a.y * b.x
    }
    let [a, b, c] = vertices;
    if cross(b - a, c - a).abs() <= f32::EPSILON {
        return false;
    }
    let sides = [
        cross(b - a, at - a),
        cross(c - b, at - b),
        cross(a - c, at - c),
    ];
    sides.iter().all(|v| *v >= 0.0) || sides.iter().all(|v| *v <= 0.0)
}

fn resized(original: &Annotation, handle: Handle, at: Point) -> Annotation {
    let mut annotation = original.clone();
    let bounds = interaction_bounds(original);
    let rot = crate::rotation::Rotation::new(original.shape_angle);
    let at = if original.shape_angle == 0 {
        at
    } else {
        from_pos(rot.inverse().around(point(at), bounds.center()))
    };
    match handle {
        Handle::ArrowStart => {
            if let Some(c) = &mut annotation.arrow.connection {
                c.start = None;
            }
            annotation.start = at;
            if let Some(c) = &mut annotation.arrow.curve {
                c[0] = from_pos(point(c[0]) + (point(at) - point(original.start)));
            }
        }
        Handle::ArrowEnd => {
            if let Some(c) = &mut annotation.arrow.connection {
                c.end = None;
            }
            annotation.end = at;
            if let Some(c) = &mut annotation.arrow.curve {
                c[1] = from_pos(point(c[1]) + (point(at) - point(original.end)));
            }
        }
        Handle::ArrowBend => {
            annotation.arrow.elbow = false;
            // Moving both controls by 4/3 delta places B(0.5) exactly under the pointer.
            let delta = (point(at) - crate::arrow_style::curve_point(original, 0.5)) * 4. / 3.;
            annotation.arrow.curve =
                Some(crate::arrow_style::controls(original).map(|p| from_pos(p + delta)));
        }
        Handle::ArrowCurvePoint(index) => {
            let mut controls = crate::arrow_style::controls(original);
            let delta = point(at)
                - crate::arrow_style::curve_point(original, ARROW_CURVE_PARAMETERS[index]);
            // Invert the cubic's weights at t=1/4 and t=3/4. The grabbed
            // point follows the pointer exactly; the opposite adjustment point
            // and both endpoints stay fixed. Stored Bézier controls stay internal.
            controls[index] += delta * (8. / 3.);
            controls[1 - index] -= delta * (8. / 9.);
            annotation.arrow.curve = Some(controls.map(from_pos));
        }
        Handle::CalloutTail => annotation.tail = Some(at),
        Handle::MagnifySource => crate::studio::set_source_center(&mut annotation, point(at)),
        Handle::TextSize => {
            let size = point(at) - point(original.start);
            let factor = (size.x / bounds.width().max(1.0)).max(size.y / bounds.height().max(1.0));
            if let Some(path) = &mut annotation.text_style.path {
                path.scale(factor);
            }
            crate::rich_text::scale_sizes(&mut annotation, factor);
        }
        _ => {
            let opposite = match handle {
                Handle::TopLeft => bounds.right_bottom(),
                Handle::TopRight => bounds.left_bottom(),
                Handle::BottomLeft => bounds.right_top(),
                Handle::BottomRight | Handle::Right | Handle::Bottom => bounds.left_top(),
                Handle::Left | Handle::Top => bounds.right_bottom(),
                _ => unreachable!(),
            };
            let mut corner = match handle {
                Handle::Left => Pos2::new(at.x, bounds.top()),
                Handle::Right => Pos2::new(at.x, bounds.bottom()),
                Handle::Top => Pos2::new(bounds.left(), at.y),
                Handle::Bottom => Pos2::new(bounds.right(), at.y),
                _ => point(at),
            };
            if original.kind == AnnotationKind::Step {
                let delta = corner - opposite;
                let side = delta.x.abs().max(delta.y.abs()).max(1.0);
                let direction = Vec2::new(
                    if delta.x < 0.0 { -1.0 } else { 1.0 },
                    if delta.y < 0.0 { -1.0 } else { 1.0 },
                );
                corner = opposite + direction * side;
            }
            let mut resized = Rect::from_two_pos(opposite, corner);
            if original.shape_angle != 0 {
                // Recenter in document space so the opposite handle stays fixed.
                let center = rot.around(resized.center(), bounds.center());
                resized = Rect::from_center_size(center, resized.size());
            }
            annotation.start = from_pos(resized.min);
            annotation.end = from_pos(resized.max);
            if original.kind == AnnotationKind::Magnify && original.studio.linked {
                crate::studio::set_source_center(
                    &mut annotation,
                    crate::studio::source_center(original),
                );
            }
            if original.kind == AnnotationKind::Freehand {
                let factors =
                    resized.size().max(Vec2::splat(0.1)) / bounds.size().max(Vec2::splat(0.1));
                annotation.points = original
                    .points
                    .iter()
                    .map(|p| from_pos(resized.min + (point(*p) - bounds.min) * factors))
                    .collect();
                annotation.stroke_width = (original.stroke_width * factors.x.min(factors.y))
                    .clamp(0.1, crate::document::MAX_STROKE_WIDTH);
                freehand::sync_bounds(&mut annotation);
            }
        }
    }
    if original.shape_angle != 0 && matches!(handle, Handle::ArrowStart | Handle::ArrowEnd) {
        // Moving an endpoint also moves the pivot. Translate the entire path
        // so the other tip stays in place and the dragged tip follows the pointer.
        let center = interaction_bounds(&annotation).center();
        annotation = offset_annotation(&annotation, rot.around(center, bounds.center()) - center);
    }
    annotation
}

pub(crate) fn paint_checkerboard(painter: &egui::Painter, rect: Rect) {
    paint_checkerboard_at(painter, rect, rect.min);
}

const CHECKERBOARD_GRAYS: [u8; 2] = [218, 240];

fn paint_checkerboard_at(painter: &egui::Painter, rect: Rect, origin: Pos2) {
    paint_transparency_grid(painter, rect, origin, 14., CHECKERBOARD_GRAYS);
}

fn grid_key(grays: [u8; 2]) -> egui::Id {
    egui::Id::new(("transparency-grid", grays))
}

#[cfg(test)]
pub(crate) fn checkerboard_texture(ctx: &egui::Context) -> Option<egui::TextureId> {
    ctx.data(|data| {
        data.get_temp::<std::sync::Arc<egui::TextureHandle>>(grid_key(CHECKERBOARD_GRAYS))
            .map(|texture| texture.id())
    })
}

/// Repeat a tiny nearest-filtered texture instead of tessellating every square.
/// Keep the phase relative to the original canvas, including when a drag
/// expands the visible area above or to the left of the original origin.
pub(crate) fn paint_transparency_grid(
    painter: &egui::Painter,
    rect: Rect,
    origin: Pos2,
    tile: f32,
    grays: [u8; 2],
) {
    let visible = rect.intersect(painter.clip_rect());
    if !visible.is_positive() {
        return;
    }
    let ctx = painter.ctx();
    let key = grid_key(grays);
    let texture = ctx
        .data(|data| data.get_temp::<std::sync::Arc<egui::TextureHandle>>(key))
        .unwrap_or_else(|| {
            let [a, b] = grays.map(Color32::from_gray);
            let handle = std::sync::Arc::new(ctx.load_texture(
                "transparency grid",
                egui::ColorImage::new([2, 2], vec![a, b, b, a]),
                egui::TextureOptions::NEAREST_REPEAT,
            ));
            ctx.data_mut(|data| data.insert_temp(key, handle.clone()));
            handle
        });
    let uv = |point: Pos2| ((point - origin) / (tile * 2.)).to_pos2();
    painter.image(
        texture.id(),
        visible,
        Rect::from_min_max(uv(visible.min), uv(visible.max)),
        Color32::WHITE,
    );
}

/// Small, high-contrast visual handles keep their larger invisible hit target.
fn paint_object_handle(painter: &egui::Painter, center: Pos2, adjustment: bool) {
    let outline = Stroke::new(1_f32, Color32::from_rgb(32, 35, 39));
    if adjustment {
        painter.add(egui::Shape::convex_polygon(
            vec![
                center + Vec2::new(0., -4.2),
                center + Vec2::new(4.2, 0.),
                center + Vec2::new(0., 4.2),
                center + Vec2::new(-4.2, 0.),
            ],
            Color32::from_rgb(255, 218, 40),
            outline,
        ));
    } else {
        painter.circle(center, 3.3, Color32::WHITE, outline);
    }
}

fn paint_selection(
    painter: &egui::Painter,
    annotation: &Annotation,
    document: &Document,
    origin: Pos2,
    scale: f32,
) {
    let bounds = mapped_bounds(interaction_bounds(annotation), document);
    let screen = Rect::from_min_max(
        origin + bounds.min.to_vec2() * scale,
        origin + bounds.max.to_vec2() * scale,
    );
    if !annotation.kind.is_shape()
        && !matches!(
            annotation.kind,
            AnnotationKind::Arrow | AnnotationKind::Callout | AnnotationKind::Step
        )
    {
        // Shapes already define their edges. Only surround content that needs a
        // selection box, keeping the hairline outside its pixels or stroke.
        for stroke in [
            Stroke::new(1.8_f32, Color32::WHITE),
            Stroke::new(0.7_f32, Color32::from_gray(80)),
        ] {
            painter.rect_stroke(screen.expand(3.), 0, stroke, StrokeKind::Middle);
        }
    }
    for (handle, position) in handles(annotation) {
        let center = origin + output_point(from_pos(position), document).to_vec2() * scale;
        let adjustment = matches!(
            handle,
            Handle::ArrowCurvePoint(_) | Handle::CalloutTail | Handle::MagnifySource
        ) || (matches!(handle, Handle::ArrowBend)
            && (annotation.arrow.curve.is_none() || annotation.arrow.elbow));
        paint_object_handle(painter, center, adjustment);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_dialog_buttons_close_and_only_apply_commits_path_text() {
        fn click(label: &str, mut draw: impl FnMut(&egui::Context)) {
            let ctx = egui::Context::default();
            crate::appearance::apply(&ctx);
            ctx.enable_accesskit();
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(900., 560.));
            let mut frame = |events| {
                ctx.run(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        events,
                        ..Default::default()
                    },
                    &mut draw,
                )
            };
            for _ in 0..3 {
                frame(vec![]);
            }
            let tree = frame(vec![]).platform_output.accesskit_update.unwrap();
            let bounds = tree
                .nodes
                .iter()
                .find_map(|(_, node)| {
                    (node.label() == Some(label))
                        .then(|| node.bounds())
                        .flatten()
                })
                .unwrap_or_else(|| panic!("missing {label}"));
            let pos = Pos2::new(
                ((bounds.x0 + bounds.x1) / 2.) as f32,
                ((bounds.y0 + bounds.y1) / 2.) as f32,
            );
            assert!(screen.contains(pos), "{label} outside window at {pos:?}");
            for pressed in [true, false] {
                frame(vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        pressed,
                        button: egui::PointerButton::Primary,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
            }
        }

        for label in ["Close dialog", "Done"] {
            let mut editor = EditorState {
                toolbar_customizer: true,
                ..Default::default()
            };
            click(label, |ctx| editor.customize_toolbar(ctx));
            assert!(!editor.toolbar_customizer, "{label}");
        }
        let mut stamp = crate::stamp_designer::Designer::new(None, None, "Custom".into());
        let mut result = None;
        click("Close dialog", |ctx| {
            if result.is_none() {
                result = stamp.show(ctx, &[]);
            }
        });
        assert!(matches!(
            result,
            Some(crate::stamp_designer::Action::Cancel)
        ));
        for label in ["Close dialog", "Cancel", "Apply"] {
            let mut editor = EditorState::default();
            let mut text = editor.new_annotation(AnnotationKind::Text, Point { x: 20., y: 20. });
            text.text_style.path = Some(Default::default());
            text.text = "Original".into();
            let mut document = Document {
                image: std::sync::Arc::new(image::RgbaImage::new(200, 200)),
                annotations: vec![text],
                geometry: Default::default(),
            };
            let mut history = EditHistory::new(document.edit_state());
            editor.open_text_editor(0, document.edit_state(), &document);
            document.annotations[0].text = "Draft".into();
            click(label, |ctx| {
                if let Some(draft) = editor.text_dialog.take() {
                    editor.path_text_dialog(ctx, draft, &mut document, &mut history);
                }
            });
            assert!(editor.text_dialog.is_none(), "{label}");
            assert_eq!(
                document.annotations[0].text,
                if label == "Apply" {
                    "Draft"
                } else {
                    "Original"
                }
            );
            assert_eq!(history.can_undo(), label == "Apply");
        }
    }

    #[test]
    fn checkerboard_reuses_one_texture_and_stays_anchored_across_clipping() {
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1920., 1080.));
        let origin = Pos2::new(28., 28.);
        let frame = |clip| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| {
                    let painter = ctx
                        .layer_painter(egui::LayerId::background())
                        .with_clip_rect(clip);
                    paint_checkerboard_at(&painter, screen, origin);
                },
            )
        };
        let first = frame(screen);
        assert_eq!(first.shapes.len(), 1);
        let egui::Shape::Mesh(mesh) = &first.shapes[0].shape else {
            panic!("expected grid mesh")
        };
        assert_eq!(mesh.vertices.len(), 4);
        let id = mesh.texture_id;
        let (_, upload) = first
            .textures_delta
            .set
            .iter()
            .find(|(key, _)| *key == id)
            .unwrap();
        assert_eq!(upload.options, egui::TextureOptions::NEAREST_REPEAT);
        assert_eq!(upload.image.size(), [2, 2]);

        let visible = Rect::from_min_max(Pos2::new(14., 0.), Pos2::new(84., 56.));
        let second = frame(visible);
        assert!(second.textures_delta.set.iter().all(|(key, _)| *key != id));
        let egui::Shape::Mesh(mesh) = &second.shapes[0].shape else {
            panic!("expected grid mesh")
        };
        assert_eq!(mesh.texture_id, id);
        assert_eq!(mesh.calc_bounds(), visible);
        for vertex in &mesh.vertices {
            assert_eq!(vertex.uv, ((vertex.pos - origin) / 28.).to_pos2());
        }
    }

    fn annotation(kind: AnnotationKind) -> Annotation {
        Annotation {
            kind,
            start: Point { x: 20.0, y: 30.0 },
            end: Point { x: 80.0, y: 90.0 },
            color: [255, 0, 0, 255],
            stroke_width: 4.0,
            fill: false,
            text: "Text".into(),
            font_size: 24.0,
            effect_size: 16,
            step_number: 1,
            tail: (kind == AnnotationKind::Callout).then_some(Point { x: 50.0, y: 110.0 }),
            text_color: [255; 4],
            group_id: None,
            layer: Default::default(),
            group_layer: Default::default(),
            area_source: None,
            area_mask: Vec::new(),
            stamp: None,
            fill_region: None,
            fill_edge: 0,
            shape_angle: 0,
            view_3d: Default::default(),
            shape_fill: None,
            text_runs: Vec::new(),
            text_style: Default::default(),
            callout_style: Default::default(),
            pixel_mask: None,
            arrow: Default::default(),
            studio: Default::default(),
            local_adjustment: Default::default(),
            points: if kind == AnnotationKind::Freehand {
                vec![Point { x: 20.0, y: 30.0 }, Point { x: 80.0, y: 90.0 }]
            } else {
                Vec::new()
            },
        }
    }

    fn hits_at(annotation: &Annotation, at: Pos2, zoom: f32) -> bool {
        let document = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(100, 100)),
            annotations: Vec::new(),
            geometry: ImageGeometry::default(),
        };
        hits_transformed(annotation, from_pos(at), zoom, &document)
    }

    #[test]
    fn rotated_shape_handles_and_hits_follow_its_visible_edges() {
        let mut a = annotation(AnnotationKind::Rectangle);
        a.fill = true;
        a.start = Point { x: 10., y: 40. };
        a.end = Point { x: 90., y: 60. };
        a.shape_angle = 90_000;
        assert!(hits_at(&a, Pos2::new(50., 20.), 1.));
        assert!(!hits_at(&a, Pos2::new(20., 50.), 1.));
        let handle = |a: &Annotation, h| {
            handles(a)
                .into_iter()
                .find(|(which, _)| *which == h)
                .unwrap()
                .1
        };
        assert_eq!(handle(&a, Handle::Right), Pos2::new(50., 90.));
        for angle in [90_000, -45_000, 27_300] {
            a.shape_angle = angle;
            let fixed = handle(&a, Handle::TopLeft);
            let next = handle(&a, Handle::BottomRight) + egui::vec2(5., 7.);
            let b = resized(&a, Handle::BottomRight, from_pos(next));
            assert!(handle(&b, Handle::TopLeft).distance(fixed) < 0.001);
            assert!(handle(&b, Handle::BottomRight).distance(next) < 0.001);
            assert_eq!(b.shape_angle, angle);
        }
    }

    #[test]
    fn rotated_arrow_handles_follow_the_path_and_keep_the_opposite_tip_fixed() {
        let mut a = annotation(AnnotationKind::Arrow);
        a.start = Point { x: 10., y: 50. };
        a.end = Point { x: 90., y: 50. };
        a.shape_angle = 90_000;
        assert!(hits_at(&a, Pos2::new(50., 22.), 1.));
        assert!(!hits_at(&a, Pos2::new(22., 50.), 1.));
        let handle = |a: &Annotation, h| handles(a).into_iter().find(|(id, _)| *id == h).unwrap().1;
        assert_eq!(handle(&a, Handle::ArrowEnd), Pos2::new(50., 90.));
        let bend = Pos2::new(80., 50.);
        a = resized(&a, Handle::ArrowBend, from_pos(bend));
        assert!(handle(&a, Handle::ArrowBend).distance(bend) < 0.001);
        assert!(hits_at(&a, bend, 1.));
        assert!(render::annotation_bounds(&a).contains(bend));
        for angle in [90_000, -45_000, 27_300] {
            a.shape_angle = angle;
            for (drag, anchor) in [
                (Handle::ArrowStart, Handle::ArrowEnd),
                (Handle::ArrowEnd, Handle::ArrowStart),
                (Handle::ArrowCurvePoint(0), Handle::ArrowCurvePoint(1)),
                (Handle::ArrowCurvePoint(1), Handle::ArrowCurvePoint(0)),
            ] {
                let target = handle(&a, drag) + egui::vec2(9., -5.);
                let moved = resized(&a, drag, from_pos(target));
                assert!(handle(&moved, drag).distance(target) < 0.001);
                assert!(handle(&moved, anchor).distance(handle(&a, anchor)) < 0.001);
                assert_eq!(moved.shape_angle, angle);
            }
        }
    }

    #[test]
    fn rotated_arrows_match_export_and_reopen_editable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("arrow.myimage");
        let mut a = annotation(AnnotationKind::Arrow);
        a.start = Point { x: 10., y: 50. };
        a.end = Point { x: 90., y: 50. };
        a.shape_angle = 90_000;
        a.arrow.start = crate::arrow_style::Endpoint::Triangle;
        let mut doc = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(100, 100)),
            annotations: vec![a.clone()],
            geometry: Default::default(),
        };
        let pixels = render::flatten(&doc).unwrap();
        assert_eq!(pixels.get_pixel(22, 50)[3], 0);
        assert!(pixels.get_pixel(50, 22)[3] > 200);
        let mut elbow = a.clone();
        elbow.arrow.elbow = true;
        elbow.start.y = 35.;
        elbow.end.y = 65.;
        let ctx = egui::Context::default();
        for arrow in [
            a.clone(),
            elbow,
            resized(&a, Handle::ArrowBend, Point { x: 80., y: 50. }),
        ] {
            doc.annotations[0] = arrow;
            let bounds = render::annotation_bounds(&doc.annotations[0]).expand(1.);
            let preview = ctx.run(Default::default(), |ctx| {
                render::paint_annotations(
                    &ctx.layer_painter(egui::LayerId::background()),
                    &doc.annotations,
                    Pos2::ZERO,
                    1.,
                );
            });
            let mut visible = Rect::NOTHING;
            for shape in preview.shapes {
                if let egui::Shape::Mesh(mesh) = shape.shape {
                    visible = visible.union(mesh.calc_bounds());
                }
            }
            assert!(
                visible.height() >= 79. && bounds.contains_rect(visible),
                "{visible:?} vs {bounds:?}"
            );
            let pixels = render::flatten(&doc).unwrap();
            assert!(
                pixels
                    .enumerate_pixels()
                    .filter(|(_, _, p)| p[3] > 0)
                    .all(|(x, y, _)| bounds.contains(Pos2::new(x as f32, y as f32)))
            );
            crate::document::save_project(&doc, &path).unwrap();
            let reopened = crate::document::load_project(&path).unwrap();
            assert_eq!(reopened.edit_state(), doc.edit_state());
            assert_eq!(render::flatten(&reopened).unwrap(), pixels);
        }
        let mut bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[8..12], &33u32.to_le_bytes());
        bytes[8..12].copy_from_slice(&32u32.to_le_bytes());
        std::fs::write(&path, bytes).unwrap();
        assert!(
            crate::document::load_project(&path)
                .unwrap_err()
                .contains("Arrow rotation")
        );
        doc.annotations[0].shape_angle = 0;
        crate::document::save_project(&doc, &path).unwrap();
        assert_ne!(&std::fs::read(&path).unwrap()[8..12], &33u32.to_le_bytes());
    }

    #[test]
    fn objects_mode_selects_and_bends_arrows_and_arrow_tool_draws_over_them() {
        let mut a = annotation(AnnotationKind::Arrow);
        a.start = Point { x: 30., y: 160. };
        a.end = Point { x: 260., y: 160. };
        let mut d = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(400, 300)),
            annotations: vec![a],
            geometry: Default::default(),
        };
        let mut e = EditorState {
            tool: Tool::Select,
            ..Default::default()
        };
        let mut h = EditHistory::new(d.edit_state());
        // First body click selects, rather than creating a second arrow.
        e.begin_gesture(Point { x: 100., y: 160. }, 1., &mut d);
        assert!(matches!(
            e.gesture.as_ref().unwrap().kind,
            GestureKind::Move(0)
        ));
        e.finish_annotation_gesture(&mut d, &mut h);
        e.reconcile_selection(&d);
        assert_eq!(d.annotations.len(), 1);
        assert!(!h.can_undo());
        assert_eq!(
            e.canvas_cursor(Point { x: 100., y: 160. }, 1., &d),
            CursorIcon::Grab
        );
        let middle = crate::arrow_style::curve_point(&d.annotations[0], 0.5);
        e.begin_gesture(from_pos(middle), 1., &mut d);
        assert!(matches!(
            e.gesture.as_ref().unwrap().kind,
            GestureKind::Resize(0, Handle::ArrowBend)
        ));
        e.update_gesture(
            Point {
                x: middle.x,
                y: 80.,
            },
            &mut d,
        );
        e.finish_annotation_gesture(&mut d, &mut h);
        e.reconcile_selection(&d);
        let curved = d.edit_state();
        assert!((crate::arrow_style::curve_point(&d.annotations[0], 0.5).y - 80.).abs() < 0.01);
        assert!(hits_at(&d.annotations[0], Pos2::new(middle.x, 80.), 1.));
        assert!(!hits_at(&d.annotations[0], middle, 1.));
        assert!(h.undo(&mut d));
        assert!(d.annotations[0].arrow.curve.is_none());
        assert!(h.redo(&mut d));
        assert_eq!(d.edit_state(), curved);
        let moved = offset_annotation(&d.annotations[0], Vec2::new(10., 12.));
        assert_eq!(
            moved.arrow.curve.unwrap()[0],
            from_pos(point(d.annotations[0].arrow.curve.unwrap()[0]) + Vec2::new(10., 12.))
        );
        // New arrows use appearance, never another object's absolute curve points.
        assert!(
            e.new_annotation(AnnotationKind::Arrow, Point { x: 5., y: 5. })
                .arrow
                .curve
                .is_none()
        );
        e.choose_tool(Tool::Arrow, &mut d, &mut h);
        e.begin_gesture(
            from_pos(crate::arrow_style::curve_point(&d.annotations[0], 0.5)),
            1.,
            &mut d,
        );
        assert!(matches!(
            e.gesture.as_ref().unwrap().kind,
            GestureKind::Draw(1)
        ));
    }

    #[test]
    fn on_curve_handles_follow_drag_and_keep_the_opposite_point_and_endpoints_fixed() {
        let mut arrow = annotation(AnnotationKind::Arrow);
        arrow.start = Point { x: 40., y: 180. };
        arrow.end = Point { x: 350., y: 160. };
        arrow.arrow.curve = Some([Point { x: 120., y: 20. }, Point { x: 270., y: 260. }]);
        for index in 0..2 {
            let mut d = Document {
                image: std::sync::Arc::new(image::RgbaImage::new(400, 300)),
                annotations: vec![arrow.clone()],
                geometry: Default::default(),
            };
            let before = d.edit_state();
            let mut h = EditHistory::new(before.clone());
            let mut e = EditorState {
                tool: Tool::Select,
                ..Default::default()
            };
            e.select(Some(0), &d);
            let grabbed = crate::arrow_style::curve_point(&arrow, ARROW_CURVE_PARAMETERS[index]);
            let opposite =
                crate::arrow_style::curve_point(&arrow, ARROW_CURVE_PARAMETERS[1 - index]);
            let handle = handles(&arrow)
                .into_iter()
                .find(|(h, _)| matches!(h, Handle::ArrowCurvePoint(i) if *i == index))
                .unwrap();
            assert_eq!(
                handle.1, grabbed,
                "The visible handle must lie on the curve"
            );
            assert!(hits_at(&arrow, grabbed, 1.));
            e.begin_gesture(from_pos(grabbed), 1., &mut d);
            assert!(
                matches!(e.gesture.as_ref().unwrap().kind, GestureKind::Resize(0, Handle::ArrowCurvePoint(i)) if i == index)
            );
            for delta in [
                Vec2::new(12., -30.),
                Vec2::new(-24., 45.),
                Vec2::new(30., 25.),
            ] {
                let target = grabbed + delta;
                e.update_gesture(from_pos(target), &mut d);
                let a = &d.annotations[0];
                assert!(
                    crate::arrow_style::curve_point(a, ARROW_CURVE_PARAMETERS[index])
                        .distance(target)
                        < 0.001
                );
                assert!(
                    crate::arrow_style::curve_point(a, ARROW_CURVE_PARAMETERS[1 - index])
                        .distance(opposite)
                        < 0.001
                );
                assert_eq!((a.start, a.end), (arrow.start, arrow.end));
            }
            e.finish_annotation_gesture(&mut d, &mut h);
            let after = d.edit_state();
            assert!(h.undo(&mut d));
            assert_eq!(d.edit_state(), before);
            assert!(!h.can_undo(), "A drag must be one undo step");
            assert!(h.redo(&mut d));
            assert_eq!(d.edit_state(), after);
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("direct-curve.myimage");
            crate::document::save_project(&d, &path).unwrap();
            let reopened = crate::document::load_project(&path).unwrap();
            assert_eq!(reopened.edit_state(), after);
            for (h, p) in handles(&reopened.annotations[0]) {
                if let Handle::ArrowCurvePoint(i) = h {
                    assert!(
                        p.distance(crate::arrow_style::curve_point(
                            &reopened.annotations[0],
                            ARROW_CURVE_PARAMETERS[i]
                        )) < 0.001
                    );
                }
            }
        }
    }

    #[test]
    fn dragging_both_curve_handles_keeps_thick_arrowheads_connected_and_selectable() {
        let mut a = annotation(AnnotationKind::Arrow);
        a.start = Point { x: 45., y: 333. };
        a.end = Point { x: 256., y: 54. };
        a.stroke_width = 21.;
        a.arrow.start = crate::arrow_style::Endpoint::Triangle;
        a = resized(&a, Handle::ArrowBend, Point { x: 250., y: 167. });
        a = resized(&a, Handle::ArrowCurvePoint(0), Point { x: 172., y: 244. });
        a = resized(&a, Handle::ArrowCurvePoint(1), Point { x: 278., y: 104. });
        let d = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(360, 380)),
            annotations: vec![a],
            geometry: Default::default(),
        };
        let a = &d.annotations[0];
        let flat = crate::render::flatten(&d).unwrap();
        let parts = crate::arrow_style::parts(a);
        let shaft = &parts[0].points;
        for (tip, join) in [
            (point(a.start), shaft[0]),
            (point(a.end), *shaft.last().unwrap()),
        ] {
            // Follow the solid center line from just inside each tip through its join.
            for i in 3..=50 {
                let p = tip.lerp(join, i as f32 / 50.);
                assert!(
                    flat.get_pixel(p.x as u32, p.y as u32)[3] > 127,
                    "Gap at {p:?}"
                );
                assert!(hits_transformed(a, from_pos(p), 1., &d), "Miss at {p:?}");
            }
        }
    }

    #[test]
    fn switching_a_curve_to_an_elbow_places_the_bend_handle_on_the_visible_route() {
        let mut a = annotation(AnnotationKind::Arrow);
        a.start = Point { x: 20., y: 30. };
        a.end = Point { x: 260., y: 180. };
        a.arrow.curve = Some([Point { x: 60., y: 260. }, Point { x: 210., y: 260. }]);
        let original_bend = crate::arrow_style::curve_point(&a, 0.5);
        a.arrow.elbow = true;
        let (_, bend) = handles(&a)
            .into_iter()
            .find(|(h, _)| *h == Handle::ArrowBend)
            .unwrap();
        assert!(hits_at(&a, bend, 1.));
        let target = bend + Vec2::new(0., 35.);
        let adjusted = resized(&a, Handle::ArrowBend, from_pos(target));
        assert!(crate::arrow_style::curve_point(&adjusted, 0.5).distance(target) < 0.001);
        a.arrow.elbow = false;
        assert_eq!(crate::arrow_style::curve_point(&a, 0.5), original_bend);
    }

    #[test]
    fn on_curve_handles_hit_after_rotation_resize_and_zoom() {
        let mut arrow = annotation(AnnotationKind::Arrow);
        arrow.start = Point { x: 40., y: 180. };
        arrow.end = Point { x: 350., y: 160. };
        arrow.arrow.curve = Some([Point { x: 120., y: 20. }, Point { x: 270., y: 260. }]);
        let d = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(400, 300)),
            annotations: vec![arrow],
            geometry: ImageGeometry {
                quarter_turns: 1,
                resize: Some([600, 800]),
                ..Default::default()
            },
        };
        for zoom in [0.25, 1., 2.] {
            for (index, t) in ARROW_CURVE_PARAMETERS.into_iter().enumerate() {
                let p = crate::arrow_style::curve_point(&d.annotations[0], t);
                assert!(
                    matches!(hit_document_handle(&d.annotations[0], from_pos(p), zoom, &d), Some(Handle::ArrowCurvePoint(i)) if i == index)
                );
                let moved = resized(
                    &d.annotations[0],
                    Handle::ArrowCurvePoint(index),
                    from_pos(p + Vec2::new(10., 15.)),
                );
                let screen = output_point(from_pos(crate::arrow_style::curve_point(&moved, t)), &d)
                    .to_vec2()
                    * zoom;
                let expected = output_point(from_pos(p + Vec2::new(10., 15.)), &d).to_vec2() * zoom;
                assert!((screen - expected).length() < 0.001);
            }
        }
    }

    #[test]
    fn shape_side_handles_resize_one_axis_and_preserve_editable_history() {
        for kind in [
            AnnotationKind::Rectangle,
            AnnotationKind::RoundedRectangle,
            AnnotationKind::Ellipse,
            AnnotationKind::Triangle,
        ] {
            for (handle, delta) in [
                (Handle::Left, Vec2::new(-10., 12.)),
                (Handle::Right, Vec2::new(30., 12.)),
                (Handle::Top, Vec2::new(12., -10.)),
                (Handle::Bottom, Vec2::new(12., 30.)),
            ] {
                let a = annotation(kind);
                let original = interaction_bounds(&a);
                let mut d = Document {
                    image: std::sync::Arc::new(image::RgbaImage::new(400, 300)),
                    annotations: vec![a],
                    geometry: Default::default(),
                };
                let mut e = EditorState {
                    tool: Tool::Select,
                    ..Default::default()
                };
                e.select(Some(0), &d);
                let before = d.edit_state();
                let mut history = EditHistory::new(before.clone());
                let positions = handles(&d.annotations[0]);
                assert_eq!(positions.len(), 8);
                let anchor = positions.into_iter().find(|(h, _)| *h == handle).unwrap().1;
                // A slightly off-center press should keep the same grab offset.
                let press = anchor + Vec2::splat(1.);
                e.begin_gesture(from_pos(press), 1., &mut d);
                assert!(
                    matches!(e.gesture.as_ref().unwrap().kind, GestureKind::Resize(0, h) if h == handle)
                );
                e.update_gesture(from_pos(press), &mut d);
                assert_eq!(d.edit_state(), before, "Clicking a handle must not edit");
                e.update_gesture(from_pos(press + delta), &mut d);
                let bounds = interaction_bounds(&d.annotations[0]);
                match handle {
                    Handle::Left | Handle::Right => {
                        assert_eq!(bounds.y_range(), original.y_range());
                        if handle == Handle::Left {
                            assert_eq!(bounds.right(), original.right());
                            assert_eq!(bounds.left(), original.left() + delta.x);
                        } else {
                            assert_eq!(bounds.left(), original.left());
                            assert_eq!(bounds.right(), original.right() + delta.x);
                        }
                    }
                    _ => {
                        assert_eq!(bounds.x_range(), original.x_range());
                        if handle == Handle::Top {
                            assert_eq!(bounds.bottom(), original.bottom());
                            assert_eq!(bounds.top(), original.top() + delta.y);
                        } else {
                            assert_eq!(bounds.top(), original.top());
                            assert_eq!(bounds.bottom(), original.bottom() + delta.y);
                        }
                    }
                }
                e.finish_annotation_gesture(&mut d, &mut history);
                let after = d.edit_state();
                assert!(history.undo(&mut d));
                assert_eq!(d.edit_state(), before);
                assert!(!history.can_undo());
                assert!(history.redo(&mut d));
                assert_eq!(d.edit_state(), after);
                let dir = tempfile::tempdir().unwrap();
                let path = dir.path().join("side-resize.myimage");
                crate::document::save_project(&d, &path).unwrap();
                assert_eq!(
                    crate::document::load_project(&path).unwrap().edit_state(),
                    after
                );
            }
        }
    }

    #[test]
    fn small_shape_handles_choose_nearest_point_under_zoom_and_rotation() {
        let a = annotation(AnnotationKind::RoundedRectangle);
        for quarter_turns in 0..4 {
            let d = Document {
                image: std::sync::Arc::new(image::RgbaImage::new(400, 300)),
                annotations: vec![a.clone()],
                geometry: ImageGeometry {
                    quarter_turns,
                    flip_horizontal: true,
                    resize: Some([600, 400]),
                    ..Default::default()
                },
            };
            for (handle, pos) in handles(&a) {
                // At low zoom the hit targets overlap; the nearest visible point wins.
                for zoom in [0.15, 1., 2.] {
                    assert_eq!(
                        hit_document_handle(&a, from_pos(pos), zoom, &d),
                        Some(handle)
                    );
                }
            }
            assert_eq!(
                handle_cursor(Handle::Right, &d),
                if quarter_turns % 2 == 0 {
                    CursorIcon::ResizeHorizontal
                } else {
                    CursorIcon::ResizeVertical
                }
            );
        }
    }

    #[test]
    fn movement_preserves_size_beyond_source_bounds() {
        let original = annotation(AnnotationKind::Rectangle);
        let moved = offset_annotation(&original, Vec2::new(-100.0, 100.0));
        assert_eq!(moved.start, Point { x: -80.0, y: 130.0 });
        assert_eq!(moved.end, Point { x: -20.0, y: 190.0 });
    }

    #[test]
    fn resize_crossing_opposite_corner_normalizes_rectangle() {
        let resized = resized(
            &annotation(AnnotationKind::Rectangle),
            Handle::TopLeft,
            Point { x: 100.0, y: 110.0 },
        );
        assert_eq!(resized.start, Point { x: 80.0, y: 90.0 });
        assert_eq!(resized.end, Point { x: 100.0, y: 110.0 });
    }

    #[test]
    fn arrow_end_resize_keeps_tail_and_direction() {
        let original = annotation(AnnotationKind::Arrow);
        let resized = resized(&original, Handle::ArrowEnd, Point { x: 5.0, y: 10.0 });
        assert_eq!(resized.start, original.start);
        assert_eq!(resized.end, Point { x: 5.0, y: 10.0 });
    }

    #[test]
    fn hit_testing_uses_topmost_shape_and_visible_outline() {
        let outline = annotation(AnnotationKind::Rectangle);
        let mut filled = outline.clone();
        filled.fill = true;
        assert!(!hits_at(&outline, Pos2::new(50.0, 60.0), 1.0));
        assert!(hits_at(&filled, Pos2::new(50.0, 60.0), 1.0));
        assert_eq!(
            hit_document_annotation(
                &Document {
                    image: std::sync::Arc::new(image::RgbaImage::new(100, 100)),
                    annotations: vec![outline, filled],
                    geometry: ImageGeometry::default(),
                },
                Point { x: 20.0, y: 30.0 },
                1.0
            ),
            Some(1)
        );
    }

    #[test]
    fn arrow_hit_tolerance_remains_usable_when_zoomed_out() {
        let arrow = annotation(AnnotationKind::Arrow);
        assert!(hits_at(&arrow, Pos2::new(50.0, 70.0), 0.25));
        assert!(!hits_at(&arrow, Pos2::new(50.0, 70.0), 2.0));
    }

    #[test]
    fn arrowhead_wing_is_selectable() {
        let mut arrow = annotation(AnnotationKind::Arrow);
        arrow.end.y = arrow.start.y;
        arrow.stroke_width = 8.0;
        assert!(hits_at(&arrow, Pos2::new(58.0, 39.0), 1.0));
    }

    #[test]
    fn a_drag_is_one_undo_and_redo_restores_the_final_geometry() {
        let mut editor = EditorState {
            tool: Tool::Rectangle,
            ..EditorState::default()
        };
        let mut document = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(100, 100)),
            annotations: Vec::new(),
            geometry: ImageGeometry::default(),
        };
        let mut history = EditHistory::new(document.edit_state());
        editor.begin_gesture(Point { x: 10.0, y: 20.0 }, 1.0, &mut document);
        editor.update_gesture(Point { x: 30.0, y: 40.0 }, &mut document);
        editor.update_gesture(Point { x: 70.0, y: 80.0 }, &mut document);
        assert!(!history.can_undo());
        editor.finish_gesture(&mut document, &mut history);
        assert_eq!(document.annotations.len(), 1);
        assert!(history.undo(&mut document));
        assert!(document.annotations.is_empty());
        assert!(!history.can_undo());
        assert!(history.redo(&mut document));
        assert_eq!(document.annotations[0].start, Point { x: 10.0, y: 20.0 });
        assert_eq!(document.annotations[0].end, Point { x: 70.0, y: 80.0 });
    }

    #[test]
    fn empty_drag_does_not_dirty_the_document() {
        let mut editor = EditorState {
            tool: Tool::Rectangle,
            ..EditorState::default()
        };
        let mut document = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(100, 100)),
            annotations: Vec::new(),
            geometry: ImageGeometry::default(),
        };
        let mut history = EditHistory::new(document.edit_state());
        editor.begin_gesture(Point { x: 10.0, y: 20.0 }, 1.0, &mut document);
        editor.finish_gesture(&mut document, &mut history);
        assert!(document.annotations.is_empty());
        assert!(!history.is_dirty(&document));
        assert!(!history.can_undo());
    }

    #[test]
    fn privacy_regions_draw_move_resize_and_adjust_with_undo() {
        for tool in [Tool::Blur, Tool::Pixelate] {
            let original = std::sync::Arc::new(image::RgbaImage::from_pixel(
                200,
                160,
                image::Rgba([100, 120, 140, 255]),
            ));
            let mut document = Document {
                image: original.clone(),
                annotations: Vec::new(),
                geometry: ImageGeometry::default(),
            };
            let mut history = EditHistory::new(document.edit_state());
            let mut editor = EditorState {
                tool,
                ..Default::default()
            };
            editor.begin_gesture(Point { x: 10.0, y: 20.0 }, 1.0, &mut document);
            editor.update_gesture(Point { x: 70.0, y: 80.0 }, &mut document);
            editor.finish_gesture(&mut document, &mut history);
            assert_eq!(document.annotations[0].kind, tool.kind().unwrap());
            assert_eq!(document.annotations[0].effect_size, 16);

            editor.tool = Tool::Select;
            editor.begin_gesture(Point { x: 40.0, y: 50.0 }, 1.0, &mut document);
            editor.update_gesture(Point { x: 50.0, y: 60.0 }, &mut document);
            editor.finish_gesture(&mut document, &mut history);
            assert_eq!(document.annotations[0].start, Point { x: 20.0, y: 30.0 });
            assert_eq!(document.annotations[0].end, Point { x: 80.0, y: 90.0 });

            editor.begin_gesture(Point { x: 80.0, y: 90.0 }, 1.0, &mut document);
            editor.update_gesture(Point { x: 100.0, y: 110.0 }, &mut document);
            editor.finish_gesture(&mut document, &mut history);
            assert_eq!(document.annotations[0].end, Point { x: 100.0, y: 110.0 });
            editor.effect_size = 42;
            editor.apply_inspector(&mut document, &mut history);
            assert_eq!(document.annotations[0].effect_size, 42);

            assert!(history.undo(&mut document));
            editor.reconcile_selection(&document);
            assert_eq!(editor.effect_size, 16);
            assert!(history.redo(&mut document));
            editor.reconcile_selection(&document);
            assert_eq!(editor.effect_size, 42);
            assert!(std::sync::Arc::ptr_eq(&original, &document.image));

            for _ in 0..4 {
                assert!(history.undo(&mut document));
            }
            assert!(document.annotations.is_empty());
            assert!(!history.is_dirty(&document));
        }
    }

    #[test]
    fn privacy_regions_are_selectable_inside_after_crop_rotation_and_resize() {
        let mut document = transformed_document();
        for kind in [AnnotationKind::Blur, AnnotationKind::Pixelate] {
            document.annotations[0] = annotation(kind);
            let region = &document.annotations[0];
            assert!(!region.fill);
            let bounds = mapped_bounds(interaction_bounds(region), &document);
            for zoom in [0.25, 1.0, 2.0] {
                let center = document
                    .geometry
                    .inverse_point(from_pos(bounds.center()), original_size(&document));
                assert_eq!(hit_document_annotation(&document, center, zoom), Some(0));
                let outside = document.geometry.inverse_point(
                    from_pos(bounds.right_center() + Vec2::new(5.0 / zoom, 0.0)),
                    original_size(&document),
                );
                assert_eq!(hit_document_annotation(&document, outside, zoom), None);
                assert!(hit_document_handle(region, region.start, zoom, &document).is_some());
            }
        }
    }

    #[test]
    fn privacy_reordering_and_delete_preserve_editable_properties() {
        let mut document = transformed_document();
        document.annotations = vec![
            annotation(AnnotationKind::Text),
            annotation(AnnotationKind::Blur),
            annotation(AnnotationKind::Pixelate),
        ];
        let before = document.edit_state();
        let mut editor = EditorState::default();
        let mut history = EditHistory::new(before.clone());
        editor.select(Some(2), &document);
        editor.reorder(&mut document, &mut history, false);
        assert_eq!(editor.selected, Some(1));
        assert_eq!(document.annotations[1].kind, AnnotationKind::Pixelate);
        editor.delete(&mut document, &mut history);
        assert_eq!(document.annotations.len(), 2);
        assert!(history.undo(&mut document));
        assert!(history.undo(&mut document));
        assert_eq!(document.edit_state(), before);
    }

    #[test]
    fn empty_privacy_region_does_not_commit() {
        for tool in [Tool::Blur, Tool::Pixelate] {
            let mut document = transformed_document();
            let before = document.edit_state();
            let mut history = EditHistory::new(before.clone());
            let mut editor = EditorState {
                tool,
                ..Default::default()
            };
            editor.begin_gesture(Point { x: 50.0, y: 60.0 }, 1.0, &mut document);
            editor.finish_gesture(&mut document, &mut history);
            assert_eq!(document.edit_state(), before);
            assert!(!history.can_undo());
        }
    }

    fn canvas_frame(
        editor: &mut EditorState,
        document: &mut Document,
        history: &mut EditHistory,
        context: &egui::Context,
        texture: &egui::TextureHandle,
        events: Vec<egui::Event>,
    ) {
        let _ = context.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(240.0))),
                events,
                ..Default::default()
            },
            |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    editor.canvas(
                        ui,
                        document,
                        history,
                        texture,
                        &mut Default::default(),
                        Rect::NOTHING,
                    );
                });
            },
        );
    }

    fn button_event(position: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: position,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn ellipse_inputs_select_pixels_from_the_canvas_margin() {
        for (shift, width) in [(true, 40.), (false, 60.)] {
            let context = egui::Context::default();
            let texture = context.load_texture(
                "shapes",
                egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
                Default::default(),
            );
            let mut document = Document {
                image: std::sync::Arc::new(image::RgbaImage::new(100, 100)),
                annotations: vec![],
                geometry: Default::default(),
            };
            let mut history = EditHistory::new(document.edit_state());
            let mut editor = EditorState {
                tool: Tool::Area,
                fit: false,
                region_shape: RegionShape::Ellipse,
                ..Default::default()
            };
            let start = egui::pos2(50., 110.);
            let end = egui::pos2(130., 150.);
            let mut press = button_event(start, true);
            if let egui::Event::PointerButton { modifiers, .. } = &mut press {
                modifiers.shift = shift;
            }
            for events in [
                vec![],
                vec![egui::Event::PointerMoved(start), press],
                vec![egui::Event::PointerMoved(end)],
                vec![button_event(end, false)],
            ] {
                canvas_frame(
                    &mut editor,
                    &mut document,
                    &mut history,
                    &context,
                    &texture,
                    events,
                );
            }
            assert_eq!(
                editor.area,
                Some(Rect::from_min_size(
                    egui::pos2(0., 40.),
                    egui::vec2(width, 40.)
                ))
            );
            assert!(editor.inside_area(Point { x: 20., y: 60. }, &document));
            assert!(!editor.inside_area(Point { x: 0.1, y: 40.1 }, &document));
            assert!(!history.can_undo());
        }
    }

    #[test]
    fn polygon_stays_open_until_closed_without_adding_annotations() {
        let ctx = egui::Context::default();
        let tex = ctx.load_texture(
            "point shape",
            egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
            Default::default(),
        );
        let mut doc = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(100, 100)),
            annotations: vec![],
            geometry: Default::default(),
        };
        let mut history = EditHistory::new(doc.edit_state());
        let mut editor = EditorState {
            tool: Tool::Area,
            fit: false,
            region_shape: RegionShape::Polygon,
            ..Default::default()
        };
        canvas_frame(&mut editor, &mut doc, &mut history, &ctx, &tex, vec![]);
        for (x, y) in [
            (80., 80.),
            (150., 95.),
            (160., 155.),
            (90., 155.),
            (80., 80.),
        ] {
            let p = egui::pos2(x, y);
            for events in [
                vec![egui::Event::PointerMoved(p), button_event(p, true)],
                vec![button_event(p, false)],
            ] {
                canvas_frame(&mut editor, &mut doc, &mut history, &ctx, &tex, events);
            }
            if (x, y) == (90., 155.) {
                assert_eq!(editor.region_vertices.len(), 4);
                assert!(editor.area.is_none());
            }
        }
        assert!(editor.region_vertices.is_empty());
        assert!(editor.inside_area(Point { x: 50., y: 50. }, &doc));
        assert!(!editor.inside_area(Point { x: 88., y: 12. }, &doc));
        assert!(doc.annotations.is_empty() && !history.can_undo());
    }

    #[test]
    fn pixel_selection_can_start_in_the_canvas_margin() {
        for existing_area in [false, true] {
            for coalesced in [false, true] {
                for (start, end, expected) in [
                    ((50., 110.), (130., 150.), Some((0., 40., 60., 80.))),
                    ((110., 50.), (150., 130.), Some((40., 0., 80., 60.))),
                    ((190., 110.), (110., 150.), Some((40., 40., 100., 80.))),
                    ((110., 190.), (150., 110.), Some((40., 40., 80., 100.))),
                    ((50., 50.), (190., 190.), Some((0., 0., 100., 100.))),
                    ((190., 190.), (50., 50.), Some((0., 0., 100., 100.))),
                    ((30., 40.), (50., 60.), None),
                ] {
                    let context = egui::Context::default();
                    let texture = context.load_texture(
                        "margin selection",
                        egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
                        Default::default(),
                    );
                    let mut document = Document {
                        image: std::sync::Arc::new(image::RgbaImage::new(100, 100)),
                        annotations: vec![],
                        geometry: Default::default(),
                    };
                    let before = document.edit_state();
                    let mut history = EditHistory::new(before.clone());
                    let mut editor = EditorState {
                        tool: Tool::Area,
                        fit: false,
                        area: existing_area
                            .then(|| Rect::from_min_size(Pos2::ZERO, Vec2::splat(100.))),
                        ..Default::default()
                    };
                    canvas_frame(
                        &mut editor,
                        &mut document,
                        &mut history,
                        &context,
                        &texture,
                        vec![],
                    );
                    let start = egui::pos2(start.0, start.1);
                    let end = egui::pos2(end.0, end.1);
                    let mut events =
                        vec![egui::Event::PointerMoved(start), button_event(start, true)];
                    if !coalesced {
                        canvas_frame(
                            &mut editor,
                            &mut document,
                            &mut history,
                            &context,
                            &texture,
                            events,
                        );
                        assert!(
                            editor.select_press.is_some(),
                            "press in margin must register a possible selection"
                        );
                        events = vec![];
                    }
                    events.extend([egui::Event::PointerMoved(end), button_event(end, false)]);
                    canvas_frame(
                        &mut editor,
                        &mut document,
                        &mut history,
                        &context,
                        &texture,
                        events,
                    );
                    let expected = expected.map(|(x1, y1, x2, y2)| {
                        Rect::from_min_max(egui::pos2(x1, y1), egui::pos2(x2, y2))
                    });
                    assert_eq!(
                        editor.area, expected,
                        "{start:?} -> {end:?}, existing={existing_area}, coalesced={coalesced}"
                    );
                    assert!(editor.area_drag.is_none());
                    assert_eq!(document.edit_state(), before);
                    assert!(!history.can_undo());
                }
            }
        }
    }

    #[test]
    fn region_drag_starts_at_workspace_edge_and_beside_canvas_resize_handle() {
        for (start, y) in [(Pos2::new(12., 110.), 40.), (Pos2::new(59., 120.), 50.)] {
            let ctx = egui::Context::default();
            let texture = ctx.load_texture(
                "workspace margin",
                egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
                Default::default(),
            );
            let mut document = Document {
                image: std::sync::Arc::new(image::RgbaImage::new(100, 100)),
                annotations: vec![],
                geometry: Default::default(),
            };
            let mut editor = EditorState {
                tool: Tool::Select,
                fit: false,
                ..Default::default()
            };
            let before = document.edit_state();
            let mut history = EditHistory::new(before.clone());
            let mut preview = Default::default();
            let end = Pos2::new(130., 150.);
            for events in [
                vec![],
                vec![egui::Event::PointerMoved(start), button_event(start, true)],
                vec![egui::Event::PointerMoved(end), button_event(end, false)],
            ] {
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(240.))),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            editor.ui(ui, &mut document, &mut history, &texture, &mut preview);
                        });
                    },
                );
            }
            assert_eq!(
                editor.area,
                Some(Rect::from_min_max(Pos2::new(0., y), Pos2::new(60., 80.))),
                "region drag must start at {start:?}"
            );
            assert_eq!(document.edit_state(), before);
            assert!(!history.can_undo());
        }
    }

    #[test]
    fn selecting_and_deselecting_keeps_canvas_stationary_and_does_not_edit_artwork() {
        for initial_inspector_open in [false, true] {
            let ctx = egui::Context::default();
            crate::appearance::apply(&ctx);
            let texture = ctx.load_texture(
                "stationary image",
                egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
                Default::default(),
            );
            let mut a = annotation(AnnotationKind::Arrow);
            a.start = Point { x: 200., y: 250. };
            a.end = Point { x: 700., y: 250. };
            let mut d = Document {
                image: std::sync::Arc::new(image::RgbaImage::new(900, 500)),
                annotations: vec![a],
                geometry: Default::default(),
            };
            let before = d.edit_state();
            let mut e = EditorState {
                tool: Tool::Select,
                ..Default::default()
            };
            if initial_inspector_open {
                e.inspector.show(InspectorPanel::Styles);
            }
            let mut h = EditHistory::new(before.clone());
            let mut preview = crate::privacy_preview::PrivacyPreview::default();
            let mut frame = |e: &mut EditorState, d: &mut Document, h: &mut EditHistory, events| {
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200., 500.))),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            e.ui(ui, d, h, &texture, &mut preview);
                        });
                    },
                );
                output
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::Mesh(m) if m.texture_id == texture.id() => {
                            Some(m.calc_bounds())
                        }
                        _ => None,
                    })
                    .fold(Rect::NOTHING, Rect::union)
            };
            for _ in 0..3 {
                frame(&mut e, &mut d, &mut h, vec![]);
            }
            let image = frame(&mut e, &mut d, &mut h, vec![]);
            assert!(image.is_positive());
            let zoom = e.zoom;
            let body = image.min + Vec2::new(300., 250.) * zoom;
            let handle = image.min + Vec2::new(450., 250.) * zoom + Vec2::new(2., 2.);
            let blank = image.min + Vec2::new(100., 60.) * zoom;
            // Blank margin away from the new canvas edge handles.
            let margin = Pos2::new(image.left() - 10., image.center().y + 40.);
            for (at, selected, tool) in [
                (body, Some(0), Tool::Select),
                (handle, Some(0), Tool::Select),
                (blank, None, Tool::Area),
                (body, Some(0), Tool::Select),
                (margin, None, Tool::Area),
            ] {
                for events in [
                    vec![egui::Event::PointerMoved(at), button_event(at, true)],
                    vec![],
                    vec![button_event(at, false)],
                    vec![],
                ] {
                    let shown = frame(&mut e, &mut d, &mut h, events);
                    assert_eq!(
                        shown, image,
                        "Selecting/deselecting changed the canvas rectangle"
                    );
                    assert_eq!(e.zoom, zoom);
                }
                assert_eq!(
                    d.edit_state(),
                    before,
                    "A click must not move or create an object"
                );
                assert!(!h.can_undo());
                assert_eq!(e.selected, selected);
                assert_eq!(e.tool, tool);
            }
            // The canvas margin must retain keyboard focus after release too.
            d.annotations[0].color = [12, 34, 56, 255];
            h.commit(before.clone(), &d);
            frame(
                &mut e,
                &mut d,
                &mut h,
                vec![egui::Event::Key {
                    key: Key::Z,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::COMMAND,
                }],
            );
            assert_eq!(
                d.edit_state(),
                before,
                "Undo must still work after margin deselection"
            );
        }
    }

    #[test]
    fn finished_drawings_select_the_new_object_and_keep_the_tool() {
        for tool in [
            Tool::Arrow,
            Tool::Rectangle,
            Tool::Ellipse,
            Tool::Shape(AnnotationKind::Triangle),
            Tool::Highlighter,
            Tool::Pen,
            Tool::Blur,
            Tool::Pixelate,
        ] {
            let mut d = Document {
                image: std::sync::Arc::new(image::RgbaImage::new(400, 300)),
                annotations: vec![],
                geometry: Default::default(),
            };
            let mut e = EditorState {
                tool,
                ..Default::default()
            };
            let mut h = EditHistory::new(d.edit_state());
            e.begin_gesture(Point { x: 40., y: 60. }, 1., &mut d);
            e.update_gesture(Point { x: 200., y: 180. }, &mut d);
            assert!(
                e.selected_indices(&d).is_empty(),
                "{tool:?} showed handles while drawing"
            );
            e.finish_annotation_gesture(&mut d, &mut h);
            assert_eq!(d.annotations.len(), 1);
            assert_eq!(e.selected_indices(&d), [0], "{tool:?}");
            assert_eq!(e.tool, tool);
            let saved = d.edit_state();
            e.begin_gesture(Point { x: 240., y: 70. }, 1., &mut d);
            e.update_gesture(Point { x: 340., y: 180. }, &mut d);
            assert!(e.selected_indices(&d).is_empty());
            e.finish_annotation_gesture(&mut d, &mut h);
            assert_eq!(e.selected_indices(&d), [1], "{tool:?}");
            assert_eq!(e.tool, tool);
            assert_eq!(d.annotations[0], saved.annotations[0]);
            assert!(h.undo(&mut d));
            assert_eq!(d.edit_state(), saved);
        }
    }

    #[test]
    fn drawing_tools_create_above_existing_artwork_without_moving_it() {
        for tool in [
            Tool::Arrow,
            Tool::Rectangle,
            Tool::Text,
            Tool::Stamp,
            Tool::Step,
            Tool::Pen,
            Tool::Highlighter,
            Tool::Blur,
            Tool::Pixelate,
        ] {
            let ctx = egui::Context::default();
            let texture = ctx.load_texture(
                "object hit",
                egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
                Default::default(),
            );
            let mut a = annotation(AnnotationKind::Rectangle);
            a.start = Point { x: 20., y: 20. };
            a.end = Point { x: 80., y: 80. };
            a.fill = true;
            let mut d = Document {
                image: std::sync::Arc::new(image::RgbaImage::new(200, 200)),
                annotations: vec![a],
                geometry: Default::default(),
            };
            let before = d.edit_state();
            let mut h = EditHistory::new(before.clone());
            let mut e = EditorState {
                tool,
                fit: false,
                ..Default::default()
            };
            canvas_frame(&mut e, &mut d, &mut h, &ctx, &texture, vec![]);
            let p = Pos2::new(70., 70.);
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: if tool.places_on_click() {
                    Modifiers::ALT
                } else {
                    Modifiers::NONE
                },
            };
            canvas_frame(
                &mut e,
                &mut d,
                &mut h,
                &ctx,
                &texture,
                vec![egui::Event::PointerMoved(p), button(p, true)],
            );
            let end = if tool.places_on_click() {
                p
            } else {
                p + Vec2::new(40., 30.)
            };
            canvas_frame(
                &mut e,
                &mut d,
                &mut h,
                &ctx,
                &texture,
                vec![egui::Event::PointerMoved(end), button(end, false)],
            );
            assert_eq!(d.annotations.len(), 2, "{tool:?} did not add an object");
            assert_eq!(d.annotations[0], before.annotations[0], "{tool:?}");
            assert_eq!(Some(d.annotations[1].kind), tool.kind());
            assert_eq!(e.text_dialog.is_some(), tool == Tool::Text);
            assert!(h.can_undo() || tool == Tool::Text);
        }
    }

    #[test]
    fn drawing_tools_select_artwork_and_continue_without_creating_a_region() {
        for tool in [Tool::Arrow, Tool::Pen, Tool::Text, Tool::Step, Tool::Stamp] {
            let ctx = egui::Context::default();
            let texture = ctx.load_texture(
                "draw and edit",
                egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
                Default::default(),
            );
            let mut box_layer =
                crate::markup_tests::object(AnnotationKind::Rectangle, [25., 25.], [85., 85.]);
            box_layer.fill = true;
            let mut d = Document {
                image: std::sync::Arc::new(image::RgbaImage::new(200, 200)),
                annotations: vec![box_layer],
                geometry: Default::default(),
            };
            let before = d.edit_state();
            let mut h = EditHistory::new(before.clone());
            let mut e = EditorState {
                tool,
                fit: false,
                snapping: false,
                ..Default::default()
            };
            let body = Pos2::new(75., 75.);
            for events in [
                vec![],
                vec![egui::Event::PointerMoved(body), button_event(body, true)],
                vec![button_event(body, false)],
            ] {
                canvas_frame(&mut e, &mut d, &mut h, &ctx, &texture, events);
            }
            assert_eq!(e.selected, Some(0), "{tool:?} did not select the object");
            assert_eq!(d.edit_state(), before);
            assert!(!h.can_undo());

            let moved = body + Vec2::new(12., 20.);
            for events in [
                vec![button_event(body, true)],
                vec![egui::Event::PointerMoved(moved)],
                vec![button_event(moved, false)],
            ] {
                canvas_frame(&mut e, &mut d, &mut h, &ctx, &texture, events);
            }
            assert_eq!(d.annotations.len(), 1);
            assert_eq!(d.annotations[0].start, Point { x: 37., y: 45. });
            assert_eq!(e.tool, tool);
            assert!(e.area.is_none());
            assert!(e.text_dialog.is_none());

            let start = Pos2::new(155., 175.);
            let end = if tool.places_on_click() {
                start
            } else {
                start + Vec2::new(25., 22.)
            };
            canvas_frame(
                &mut e,
                &mut d,
                &mut h,
                &ctx,
                &texture,
                vec![
                    egui::Event::PointerMoved(start),
                    button_event(start, true),
                    egui::Event::PointerMoved(end),
                    button_event(end, false),
                ],
            );
            if tool == Tool::Text {
                e.finish_text_editor(&mut d, &mut h, true);
            }
            assert_eq!(d.annotations.len(), 2, "{tool:?} did not draw again");
            assert_eq!(Some(d.annotations[1].kind), tool.kind());
            assert_eq!(e.tool, tool);
            assert!(e.area.is_none());
        }
    }

    #[test]
    fn select_drag_over_an_unselected_object_edits_pixels_and_click_selects_the_object() {
        let ctx = egui::Context::default();
        let texture = ctx.load_texture(
            "selection modes",
            egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
            Default::default(),
        );
        let mut layer = annotation(AnnotationKind::Rectangle);
        layer.start = Point { x: 20., y: 20. };
        layer.end = Point { x: 80., y: 80. };
        layer.fill = true;
        let mut document = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(200, 200)),
            annotations: vec![layer.clone()],
            geometry: Default::default(),
        };
        let mut history = EditHistory::new(document.edit_state());
        let mut editor = EditorState {
            fit: false,
            ..Default::default()
        };
        assert_eq!(editor.tool, Tool::Area);
        let start = Pos2::new(70., 70.);
        let end = Pos2::new(90., 90.);
        let delete = egui::Event::Key {
            key: Key::Delete,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        for events in [
            vec![],
            vec![egui::Event::PointerMoved(start), button_event(start, true)],
            vec![egui::Event::PointerMoved(end), button_event(end, false)],
        ] {
            canvas_frame(
                &mut editor,
                &mut document,
                &mut history,
                &ctx,
                &texture,
                events,
            );
            assert!(editor.selected.is_none());
        }
        assert!(editor.area.is_some());
        canvas_frame(
            &mut editor,
            &mut document,
            &mut history,
            &ctx,
            &texture,
            vec![delete.clone()],
        );
        assert_eq!(document.annotations[0], layer);
        assert_eq!(document.annotations[1].kind, AnnotationKind::DeleteArea);
        assert!(history.undo(&mut document));

        for events in [
            vec![egui::Event::PointerMoved(start), button_event(start, true)],
            vec![button_event(start, false)],
        ] {
            canvas_frame(
                &mut editor,
                &mut document,
                &mut history,
                &ctx,
                &texture,
                events,
            );
        }
        assert_eq!(editor.selected, Some(0));
        assert!(editor.area.is_none());
        canvas_frame(
            &mut editor,
            &mut document,
            &mut history,
            &ctx,
            &texture,
            vec![delete],
        );
        assert!(document.annotations.is_empty());
    }

    #[test]
    fn canvas_pointer_drag_outside_image_extends_instead_of_clamping() {
        let context = egui::Context::default();
        let texture = context.load_texture(
            "outward drag",
            egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
            Default::default(),
        );
        let mut d = Document {
            image: std::sync::Arc::new(image::RgbaImage::from_pixel(
                100,
                100,
                image::Rgba([220, 60, 40, 255]),
            )),
            annotations: vec![],
            geometry: Default::default(),
        };
        let before = d.edit_state();
        let mut h = EditHistory::new(before.clone());
        let mut e = EditorState {
            fit: false,
            tool: Tool::Area,
            area: Some(Rect::from_min_max(
                egui::pos2(20., 20.),
                egui::pos2(60., 60.),
            )),
            ..Default::default()
        };
        canvas_frame(&mut e, &mut d, &mut h, &context, &texture, vec![]);
        // The 100-pixel image is centered at (70,70) in a 240-pixel viewport.
        let start = egui::pos2(110., 110.);
        let end = egui::pos2(220., 110.);
        canvas_frame(
            &mut e,
            &mut d,
            &mut h,
            &context,
            &texture,
            vec![egui::Event::PointerMoved(start), button_event(start, true)],
        );
        canvas_frame(
            &mut e,
            &mut d,
            &mut h,
            &context,
            &texture,
            vec![egui::Event::PointerMoved(end), button_event(end, false)],
        );
        assert_eq!(d.output_size(), [170, 100]);
        assert_eq!(d.annotations[0].start, Point { x: 130., y: 20. });
        assert!(h.undo(&mut d));
        assert_eq!(d.edit_state(), before);
        assert!(!h.can_undo());
    }

    #[test]
    fn object_cursors_follow_hover_handles_and_held_moves_outside_canvas() {
        let context = egui::Context::default();
        let texture = context.load_texture(
            "cursor",
            egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
            Default::default(),
        );
        let mut a = crate::markup_tests::object(AnnotationKind::Rectangle, [20., 20.], [60., 60.]);
        a.fill = true;
        let mut d = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(100, 100)),
            annotations: vec![a],
            geometry: Default::default(),
        };
        let mut e = EditorState {
            fit: false,
            tool: Tool::Select,
            selected: Some(0),
            ..Default::default()
        };
        let mut h = EditHistory::new(d.edit_state());
        canvas_frame(&mut e, &mut d, &mut h, &context, &texture, vec![]);
        assert_eq!(
            e.canvas_cursor(Point { x: 40., y: 40. }, 1., &d),
            CursorIcon::Grab
        );
        assert_eq!(
            e.canvas_cursor(Point { x: 20., y: 20. }, 1., &d),
            CursorIcon::ResizeNwSe
        );
        assert_eq!(
            e.canvas_cursor(Point { x: 80., y: 80. }, 1., &d),
            CursorIcon::Default
        );
        let start = egui::pos2(110., 110.);
        for events in [
            vec![egui::Event::PointerMoved(start), button_event(start, true)],
            vec![egui::Event::PointerMoved(egui::pos2(250., 110.))],
        ] {
            let output = context.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(240.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        e.canvas(
                            ui,
                            &mut d,
                            &mut h,
                            &texture,
                            &mut Default::default(),
                            Rect::NOTHING,
                        );
                    });
                },
            );
            assert_eq!(output.platform_output.cursor_icon, CursorIcon::Grabbing);
        }
    }

    #[test]
    fn canvas_pinch_changes_only_view_zoom_and_keeps_annotation_selection() {
        let context = egui::Context::default();
        let texture = context.load_texture(
            "pinch",
            egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
            Default::default(),
        );
        let mut d = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(400, 200)),
            annotations: vec![],
            geometry: Default::default(),
        };
        let before = d.edit_state();
        let area = Rect::from_min_max(egui::pos2(20., 20.), egui::pos2(100., 80.));
        let mut e = EditorState {
            fit: true,
            tool: Tool::Area,
            area: Some(area),
            ..Default::default()
        };
        let mut history = EditHistory::new(before.clone());
        canvas_frame(
            &mut e,
            &mut d,
            &mut history,
            &context,
            &texture,
            vec![egui::Event::PointerMoved(egui::pos2(120., 120.))],
        );
        let fitted = e.zoom;
        canvas_frame(
            &mut e,
            &mut d,
            &mut history,
            &context,
            &texture,
            vec![egui::Event::Zoom(2.)],
        );
        assert_eq!(e.zoom, fitted * 2.);
        assert!(!e.fit);
        canvas_frame(
            &mut e,
            &mut d,
            &mut history,
            &context,
            &texture,
            vec![egui::Event::Zoom(0.5)],
        );
        assert_eq!(e.zoom, fitted);
        assert_eq!(e.area, Some(area));
        assert_eq!(d.edit_state(), before);
        assert!(!history.can_undo());
    }

    #[test]
    fn fit_shows_entire_expanding_canvas_while_pointer_is_held_without_drift() {
        let context = egui::Context::default();
        let texture = context.load_texture(
            "fit drag original",
            egui::ColorImage::new([1, 1], vec![Color32::RED]),
            Default::default(),
        );
        let mut d = Document {
            image: std::sync::Arc::new(image::RgbaImage::from_pixel(
                400,
                200,
                image::Rgba([220, 60, 40, 255]),
            )),
            annotations: vec![],
            geometry: Default::default(),
        };
        let before = d.edit_state();
        let mut history = EditHistory::new(before.clone());
        let mut e = EditorState {
            fit: true,
            tool: Tool::Area,
            area: Some(Rect::from_min_max(
                egui::pos2(180., 50.),
                egui::pos2(380., 150.),
            )),
            ..Default::default()
        };
        canvas_frame(&mut e, &mut d, &mut history, &context, &texture, vec![]);
        let zoom = e.zoom;
        let start = egui::pos2(120. + 80. * zoom, 120.);
        let end = egui::pos2(230., 120.);
        canvas_frame(
            &mut e,
            &mut d,
            &mut history,
            &context,
            &texture,
            vec![egui::Event::PointerMoved(start), button_event(start, true)],
        );
        let mut preview = crate::privacy_preview::PrivacyPreview::default();
        let mut previous = None;
        for events in [vec![egui::Event::PointerMoved(end)], vec![], vec![]] {
            let output = context.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(240.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        e.canvas(
                            ui,
                            &mut d,
                            &mut history,
                            &texture,
                            &mut preview,
                            Rect::NOTHING,
                        );
                    });
                },
            );
            assert_eq!(d.geometry, before.geometry);
            assert_eq!(e.zoom, zoom);
            assert!(!history.can_undo());
            assert!(d.annotations[0].end.x > 400.);
            let primitives = context.tessellate(output.shapes, output.pixels_per_point);
            let mesh = primitives
                .iter()
                .find_map(|p| match &p.primitive {
                    egui::epaint::Primitive::Mesh(m)
                        if m.texture_id != egui::TextureId::default() =>
                    {
                        Some((p.clip_rect, m))
                    }
                    _ => None,
                })
                .expect("current composition is visible before release");
            let bounds = mesh.1.vertices.iter().fold(Rect::NOTHING, |r, v| {
                r.union(Rect::from_min_max(v.pos, v.pos))
            });
            assert!(
                mesh.0.expand(0.1).contains_rect(bounds),
                "whole growing image must fit: {bounds:?} in {:?}",
                mesh.0
            );
            assert!(bounds.width() > 190. && bounds.width() + canvas_handles::GUTTER * 2. <= 224.);
            assert!(
                bounds.height() < 105.,
                "the view must already zoom out before release"
            );
            let current = (bounds, d.annotations[0].start, d.annotations[0].end);
            if let Some(previous) = previous {
                assert_eq!(current, previous);
            }
            previous = Some(current);
        }
        canvas_frame(
            &mut e,
            &mut d,
            &mut history,
            &context,
            &texture,
            vec![button_event(end, false)],
        );
        assert!(d.output_size()[0] > 400);
        assert!(history.undo(&mut d));
        assert_eq!(d.edit_state(), before);
    }

    #[test]
    fn held_selection_drag_paints_pixels_beyond_original_canvas_without_reframing() {
        let context = egui::Context::default();
        let texture = context.load_texture(
            "original",
            egui::ColorImage::new([1, 1], vec![Color32::RED]),
            Default::default(),
        );
        let mut d = Document {
            image: std::sync::Arc::new(image::RgbaImage::from_pixel(
                100,
                100,
                image::Rgba([220, 60, 40, 255]),
            )),
            annotations: vec![],
            geometry: Default::default(),
        };
        let before = d.edit_state();
        let mut history = EditHistory::new(before.clone());
        let mut e = EditorState {
            fit: false,
            tool: Tool::Area,
            area: Some(Rect::from_min_max(
                egui::pos2(20., 20.),
                egui::pos2(60., 60.),
            )),
            ..Default::default()
        };
        canvas_frame(&mut e, &mut d, &mut history, &context, &texture, vec![]);
        let start = egui::pos2(110., 110.);
        canvas_frame(
            &mut e,
            &mut d,
            &mut history,
            &context,
            &texture,
            vec![egui::Event::PointerMoved(start), button_event(start, true)],
        );
        let end = egui::pos2(220., 110.);
        let mut preview = crate::privacy_preview::PrivacyPreview::default();
        for events in [vec![egui::Event::PointerMoved(end)], vec![]] {
            let output = context.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(240.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        e.canvas(
                            ui,
                            &mut d,
                            &mut history,
                            &texture,
                            &mut preview,
                            Rect::NOTHING,
                        );
                    });
                },
            );
            assert_eq!(d.output_size(), [100, 100]);
            assert!(!history.can_undo());
            assert_eq!(d.annotations[0].start, Point { x: 130., y: 20. });
            assert_eq!(e.zoom, 1.);
            // The original image ends at x=170. The current textured composition
            // must actually paint across x=220 while the pointer is still held.
            let primitives = context.tessellate(output.shapes, output.pixels_per_point);
            assert!(primitives.iter().any(|p| match &p.primitive {
                egui::epaint::Primitive::Mesh(m) =>
                    m.texture_id != egui::TextureId::default()
                        && m.vertices.iter().any(|v| v.pos.x >= 239.)
                        && p.clip_rect.contains(end),
                _ => false,
            }));
        }
        canvas_frame(
            &mut e,
            &mut d,
            &mut history,
            &context,
            &texture,
            vec![egui::Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert_eq!(d.edit_state(), before);
        assert!(!history.can_undo());
        assert!(e.area_drag.is_none());
    }

    #[test]
    fn canvas_boundary_handles_accept_outer_edges_and_drags_never_move_pixels() {
        let context = egui::Context::default();
        let texture = context.load_texture(
            "boundary input",
            egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
            Default::default(),
        );
        let mut document = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(200, 200)),
            annotations: vec![],
            geometry: Default::default(),
        };
        let before = document.edit_state();
        let mut history = EditHistory::new(before.clone());
        let mut editor = EditorState {
            fit: false,
            ..Default::default()
        };
        editor.select_all_image(&mut document, &mut history);
        editor.set_area_move_mode(false, &document);
        canvas_frame(
            &mut editor,
            &mut document,
            &mut history,
            &context,
            &texture,
            vec![],
        );
        // Canvas is centered at (20,20). Begin just outside its right edge,
        // where the outer half of the handle is painted.
        for (start, end, expected) in [
            (
                egui::pos2(223., 120.),
                egui::pos2(180., 120.),
                Rect::from_min_max(Pos2::ZERO, egui::pos2(160., 200.)),
            ),
            (
                egui::pos2(100., 120.),
                egui::pos2(120., 130.),
                Rect::from_min_max(egui::pos2(20., 0.), egui::pos2(180., 200.)),
            ),
            (
                egui::pos2(200., 220.),
                egui::pos2(180., 200.),
                Rect::from_min_max(egui::pos2(20., 0.), egui::pos2(160., 180.)),
            ),
        ] {
            canvas_frame(
                &mut editor,
                &mut document,
                &mut history,
                &context,
                &texture,
                vec![egui::Event::PointerMoved(start), button_event(start, true)],
            );
            assert!(editor.area_drag.is_some());
            canvas_frame(
                &mut editor,
                &mut document,
                &mut history,
                &context,
                &texture,
                vec![egui::Event::PointerMoved(end), button_event(end, false)],
            );
            assert_eq!(editor.area, Some(expected));
            assert!(editor.area_drag.is_none());
            assert_eq!(document.edit_state(), before);
            assert!(!history.can_undo());
        }
    }

    #[test]
    fn stamp_drop_maps_to_canvas_and_outside_or_cancelled_drops_do_nothing() {
        let context = egui::Context::default();
        let texture = context.load_texture(
            "test",
            egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
            Default::default(),
        );
        let mut editor = EditorState {
            tool: Tool::Stamp,
            fit: false,
            ..Default::default()
        };
        let mut document = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(200, 200)),
            annotations: vec![],
            geometry: ImageGeometry::default(),
        };
        let mut history = EditHistory::new(document.edit_state());
        canvas_frame(
            &mut editor,
            &mut document,
            &mut history,
            &context,
            &texture,
            vec![],
        );
        let source = crate::stamps::StampSource::Builtin { id: "2705".into() };
        let position = Pos2::new(120., 120.);
        // The gallery owns the press; only its release is delivered to the canvas.
        canvas_frame(
            &mut editor,
            &mut document,
            &mut history,
            &context,
            &texture,
            vec![
                egui::Event::PointerMoved(Pos2::ZERO),
                button_event(Pos2::ZERO, true),
            ],
        );
        egui::DragAndDrop::set_payload(&context, source.clone());
        canvas_frame(
            &mut editor,
            &mut document,
            &mut history,
            &context,
            &texture,
            vec![
                egui::Event::PointerMoved(position),
                button_event(position, false),
            ],
        );
        assert_eq!(document.annotations.len(), 1);
        let stamp = &document.annotations[0];
        assert_eq!(stamp.stamp, Some(source.clone()));
        assert!(((stamp.start.x + stamp.end.x) * 0.5 - 100.).abs() < 2.);
        assert!(history.undo(&mut document));
        assert!(!history.can_undo());
        for cancel in [false, true] {
            canvas_frame(
                &mut editor,
                &mut document,
                &mut history,
                &context,
                &texture,
                vec![
                    egui::Event::PointerMoved(Pos2::ZERO),
                    button_event(Pos2::ZERO, true),
                ],
            );
            egui::DragAndDrop::set_payload(&context, source.clone());
            let end = if cancel { position } else { Pos2::ZERO };
            let mut events = vec![egui::Event::PointerMoved(end)];
            if cancel {
                events.push(egui::Event::Key {
                    key: Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                });
            }
            events.push(button_event(end, false));
            canvas_frame(
                &mut editor,
                &mut document,
                &mut history,
                &context,
                &texture,
                events,
            );
            assert!(document.annotations.is_empty());
            assert!(!history.can_undo());
        }
    }

    fn canvas_drag(coalesced: bool) {
        let context = egui::Context::default();
        let texture = context.load_texture(
            "test image",
            egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
            Default::default(),
        );
        let mut editor = EditorState {
            tool: Tool::Rectangle,
            fit: false,
            ..Default::default()
        };
        let mut document = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(200, 200)),
            annotations: Vec::new(),
            geometry: ImageGeometry::default(),
        };
        let mut history = EditHistory::new(document.edit_state());
        canvas_frame(
            &mut editor,
            &mut document,
            &mut history,
            &context,
            &texture,
            Vec::new(),
        );
        let start = Pos2::new(60.0, 60.0);
        let end = Pos2::new(150.0, 130.0);
        if coalesced {
            canvas_frame(
                &mut editor,
                &mut document,
                &mut history,
                &context,
                &texture,
                vec![
                    egui::Event::PointerMoved(start),
                    button_event(start, true),
                    egui::Event::PointerMoved(end),
                    button_event(end, false),
                ],
            );
        } else {
            canvas_frame(
                &mut editor,
                &mut document,
                &mut history,
                &context,
                &texture,
                vec![egui::Event::PointerMoved(start), button_event(start, true)],
            );
            canvas_frame(
                &mut editor,
                &mut document,
                &mut history,
                &context,
                &texture,
                vec![egui::Event::PointerMoved(end)],
            );
            canvas_frame(
                &mut editor,
                &mut document,
                &mut history,
                &context,
                &texture,
                vec![button_event(end, false)],
            );
        }
        assert_eq!(document.annotations.len(), 1);
        let annotation = &document.annotations[0];
        assert_eq!(annotation.kind, AnnotationKind::Rectangle);
        assert_eq!(point(annotation.end) - point(annotation.start), end - start);
        assert!(history.undo(&mut document));
        assert!(document.annotations.is_empty());
        assert!(!history.can_undo());
    }

    #[test]
    fn canvas_draws_from_pointer_events_across_frames() {
        canvas_drag(false);
    }

    #[test]
    fn canvas_draws_when_press_motion_and_release_arrive_in_one_frame() {
        canvas_drag(true);
    }

    #[test]
    fn background_fill_keeps_selected_object_controls_visible_but_inactive() {
        let ctx = egui::Context::default();
        crate::appearance::apply(&ctx);
        let mut document = Document {
            image: std::sync::Arc::new(image::RgbaImage::from_pixel(
                320,
                240,
                image::Rgba([80, 140, 210, 255]),
            )),
            annotations: vec![crate::markup_tests::object(
                AnnotationKind::Arrow,
                [80., 80.],
                [240., 160.],
            )],
            geometry: Default::default(),
        };
        let texture = ctx.load_texture(
            "selected object",
            crate::image_loading::color_image(&document.image),
            Default::default(),
        );
        let mut editor = EditorState::default();
        editor.select(Some(0), &document);
        editor.inspector.close();
        let mut history = EditHistory::new(document.edit_state());
        let mut preview = crate::privacy_preview::PrivacyPreview::default();
        let mut draw = |editor: &mut EditorState, document: &mut Document, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1000., 700.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        editor.ui(ui, document, &mut history, &texture, &mut preview)
                    });
                },
            )
            .shapes
            .into_iter()
            .filter(|entry| entry.shape.visual_bounding_rect().is_positive())
            .collect::<Vec<_>>()
        };
        for _ in 0..5 {
            draw(&mut editor, &mut document, vec![]);
        }
        let normal = draw(&mut editor, &mut document, vec![]);
        let bar_id = egui::Id::new("selected-object-properties")
            .with(AnnotationKind::Arrow as u8)
            .with(1_usize);
        let bar = ctx
            .memory(|m| m.area_rect(bar_id))
            .expect("selected object quick controls");
        let sender = editor.hold_fill_for_test(&document);
        assert_eq!(
            draw(&mut editor, &mut document, vec![]),
            normal,
            "background fill must retain the canvas and quick controls"
        );
        let before = document.edit_state();
        let pin = editor.inspector.preferences;
        let styles_button = bar.left_center() + egui::vec2(18., 0.);
        for pressed in [true, false] {
            draw(
                &mut editor,
                &mut document,
                vec![
                    egui::Event::PointerMoved(styles_button),
                    button_event(styles_button, pressed),
                ],
            );
        }
        assert_eq!(
            editor.inspector.preferences, pin,
            "disabled floating controls must not open Styles"
        );
        assert_eq!(document.edit_state(), before);
        sender.send(Err("Test fill failure".into())).unwrap();
        draw(&mut editor, &mut document, vec![egui::Event::PointerGone]);
        assert!(!editor.has_modal());
        assert_eq!(document.edit_state(), before);
        for pressed in [true, false] {
            draw(
                &mut editor,
                &mut document,
                vec![
                    egui::Event::PointerMoved(styles_button),
                    button_event(styles_button, pressed),
                ],
            );
        }
        assert!(
            editor.inspector.preferences.expanded,
            "the same Styles click must work after the job finishes"
        );
    }

    #[test]
    fn first_privacy_gesture_never_paints_the_original_texture() {
        let context = egui::Context::default();
        let texture = context.load_texture(
            "private original",
            egui::ColorImage::new([1, 1], vec![Color32::RED]),
            Default::default(),
        );
        for tool in [Tool::Blur, Tool::Pixelate] {
            let mut editor = EditorState {
                tool,
                fit: false,
                ..Default::default()
            };
            let mut document = Document {
                image: std::sync::Arc::new(image::RgbaImage::from_pixel(
                    200,
                    200,
                    image::Rgba([255, 0, 0, 255]),
                )),
                annotations: Vec::new(),
                geometry: ImageGeometry::default(),
            };
            let mut history = EditHistory::new(document.edit_state());
            let mut preview = crate::privacy_preview::PrivacyPreview::default();
            canvas_frame(
                &mut editor,
                &mut document,
                &mut history,
                &context,
                &texture,
                Vec::new(),
            );
            let start = Pos2::new(60.0, 60.0);
            let end = Pos2::new(150.0, 130.0);
            let frame = context.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(240.0))),
                    events: vec![
                        egui::Event::PointerMoved(start),
                        button_event(start, true),
                        egui::Event::PointerMoved(end),
                        button_event(end, false),
                    ],
                    ..Default::default()
                },
                |context| {
                    egui::CentralPanel::default().show(context, |ui| {
                        editor.canvas(
                            ui,
                            &mut document,
                            &mut history,
                            &texture,
                            &mut preview,
                            Rect::NOTHING,
                        );
                    });
                },
            );
            assert_eq!(document.annotations.len(), 1);
            assert_eq!(document.annotations[0].kind, tool.kind().unwrap());
            assert!(!frame.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Mesh(mesh) if mesh.texture_id == texture.id())), "new privacy region must never expose raw image while its preview loads");
        }
    }

    #[test]
    fn privacy_inspectors_render_at_minimum_window_size() {
        let context = egui::Context::default();
        let texture = context.load_texture(
            "privacy layout",
            egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
            Default::default(),
        );
        let mut preview = crate::privacy_preview::PrivacyPreview::default();
        for tool in [Tool::Blur, Tool::Pixelate] {
            let mut document = transformed_document();
            document.annotations[0] = annotation(tool.kind().unwrap());
            let mut editor = EditorState {
                tool,
                ..Default::default()
            };
            editor.select(Some(0), &document);
            let mut history = EditHistory::new(document.edit_state());
            let _ = context.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(980.0, 640.0))),
                    ..Default::default()
                },
                |context| {
                    egui::CentralPanel::default().show(context, |ui| {
                        editor.ui(ui, &mut document, &mut history, &texture, &mut preview);
                    });
                },
            );
            assert!(!history.is_dirty(&document));
        }
    }

    fn transformed_document() -> Document {
        Document {
            image: std::sync::Arc::new(image::RgbaImage::new(200, 160)),
            annotations: vec![annotation(AnnotationKind::Rectangle)],
            geometry: ImageGeometry {
                effects: Default::default(),
                page: None,
                viewport: None,
                flip_horizontal: false,
                flip_vertical: false,
                canvas: None,
                cutouts: [None; 16],
                crop: Some(CropRect {
                    x: 10,
                    y: 20,
                    width: 100,
                    height: 120,
                }),
                quarter_turns: 1,
                resize: Some([240, 50]),
                ..Default::default()
            },
        }
    }

    #[test]
    fn pointer_and_nudges_follow_output_axes_after_rotation_and_nonuniform_resize() {
        let document = transformed_document();
        let source = Point { x: 35.0, y: 65.0 };
        let output = output_point(source, &document);
        let rect = Rect::from_min_size(Pos2::new(23.0, 49.0), Vec2::new(120.0, 25.0));
        let recovered = image_point(rect.min + output.to_vec2() * 0.5, rect, 0.5, &document);
        assert!((recovered.x - source.x).abs() < 0.001);
        assert!((recovered.y - source.y).abs() < 0.001);
        for expected in [Vec2::new(1.0, 0.0), Vec2::new(0.0, -10.0)] {
            let delta = source_delta(expected, &document);
            let moved = Point {
                x: source.x + delta.x,
                y: source.y + delta.y,
            };
            assert!((output_point(moved, &document) - output - expected).length() < 0.001);
        }
    }

    #[test]
    fn selection_handles_have_constant_screen_tolerance_with_nonuniform_resize() {
        let document = transformed_document();
        let mut annotation = document.annotations[0].clone();
        annotation.kind = AnnotationKind::Arrow;
        let annotation = &annotation;
        let at = output_point(annotation.start, &document);
        for zoom in [0.25, 1.0, 2.0] {
            for offset in [Vec2::X, Vec2::Y] {
                let near = document
                    .geometry
                    .inverse_point(from_pos(at + offset * 7.0 / zoom), original_size(&document));
                let far = document
                    .geometry
                    .inverse_point(from_pos(at + offset * 9.0 / zoom), original_size(&document));
                assert!(hit_document_handle(annotation, near, zoom, &document).is_some());
                assert!(hit_document_handle(annotation, far, zoom, &document).is_none());
            }
        }
    }

    #[test]
    fn transformed_outline_hit_testing_tracks_the_visible_shape() {
        let document = transformed_document();
        let bounds = mapped_bounds(interaction_bounds(&document.annotations[0]), &document);
        let near = bounds.left_center() + Vec2::new(-5.0, 0.0);
        let far = bounds.left_center() + Vec2::new(-15.0, 0.0);
        let inverse = |at| {
            document
                .geometry
                .inverse_point(from_pos(at), original_size(&document))
        };
        assert_eq!(
            hit_document_annotation(&document, inverse(near), 1.0),
            Some(0)
        );
        assert_eq!(hit_document_annotation(&document, inverse(far), 1.0), None);
        assert_eq!(
            hit_document_annotation(&document, inverse(bounds.center()), 1.0),
            None
        );
    }

    #[test]
    fn crop_is_reversible_preserves_annotations_and_retains_output_scale() {
        let mut document = transformed_document();
        let original_pixels = document.image.clone();
        let before = document.edit_state();
        let mut history = EditHistory::new(before.clone());
        let mut editor = EditorState {
            tool: Tool::Crop,
            crop: Some(CropDraft {
                rect: CropRect {
                    x: 20,
                    y: 30,
                    width: 50,
                    height: 40,
                },
                drag_start: None,
            }),
            ..Default::default()
        };
        editor.apply_crop(&mut document, &mut history);
        assert_eq!(document.output_size(), [80, 25]);
        assert_eq!(document.annotations, before.annotations);
        assert!(std::sync::Arc::ptr_eq(&document.image, &original_pixels));
        assert!(history.undo(&mut document));
        assert_eq!(document.edit_state(), before);
        assert!(!history.can_undo());
        assert!(history.redo(&mut document));
        assert_eq!(document.output_size(), [80, 25]);
    }

    #[test]
    fn leaving_image_tool_cancels_unapplied_previews_without_dirtying_project() {
        let mut document = transformed_document();
        let before = document.edit_state();
        let mut history = EditHistory::new(before.clone());
        let mut editor = EditorState {
            tool: Tool::Crop,
            crop: Some(CropDraft {
                rect: CropRect {
                    x: 20,
                    y: 30,
                    width: 50,
                    height: 40,
                },
                drag_start: None,
            }),
            resize: Some(ResizeDraft {
                size: [500, 300],
                ..ResizeDraft::new([500, 300])
            }),
            ..Default::default()
        };
        editor.finish_gesture(&mut document, &mut history);
        assert!(editor.crop.is_none());
        assert!(!editor.has_modal());
        assert_eq!(document.edit_state(), before);
        assert!(!history.is_dirty(&document));
        assert!(!history.can_undo());
    }

    #[test]
    fn rotation_swaps_resize_axes_and_invalid_geometry_cannot_commit() {
        let mut document = transformed_document();
        let before = document.edit_state();
        let mut history = EditHistory::new(before.clone());
        let mut editor = EditorState::default();
        editor.rotate(&mut document, &mut history, true);
        assert_eq!(document.output_size(), [50, 240]);
        assert_eq!(document.geometry.quarter_turns, 2);
        assert!(history.undo(&mut document));
        assert_eq!(document.edit_state(), before);
        let mut invalid = document.geometry;
        invalid.resize = Some([32_768, 32_768]);
        assert!(!editor.apply_geometry(&mut document, &mut history, invalid));
        assert_eq!(document.edit_state(), before);
        assert!(!history.can_undo());
    }

    #[test]
    fn crop_marquee_rounds_outward_and_clamps_to_source_edges() {
        let document = transformed_document();
        assert_eq!(
            crop_between(
                Point { x: -2.0, y: 159.2 },
                Point { x: 45.1, y: 12.7 },
                &document
            ),
            CropRect {
                x: 0,
                y: 12,
                width: 46,
                height: 148
            }
        );
        assert_eq!(
            crop_between(
                Point { x: 200.0, y: 160.0 },
                Point { x: 200.0, y: 160.0 },
                &document
            ),
            CropRect {
                x: 199,
                y: 159,
                width: 1,
                height: 1
            }
        );
    }

    #[test]
    fn aspect_lock_constrains_both_axes_at_the_dimension_limit() {
        let mut draft = ResizeDraft {
            size: [32_768, 100],
            ratio: 0.25,
            ..ResizeDraft::new([32_768, 100])
        };
        draft.constrain_axis(0);
        assert_eq!(draft.size, [8192, 32_768]);
        draft.ratio = 4.0;
        draft.size = [100, 32_768];
        draft.constrain_axis(1);
        assert_eq!(draft.size, [32_768, 8192]);
        draft.size[0] = 1;
        draft.constrain_axis(0);
        assert_eq!(draft.size, [4, 1]);
    }

    #[test]
    fn transformed_canvas_centers_the_output_not_the_original_dimensions() {
        let context = egui::Context::default();
        let texture = context.load_texture(
            "centering test",
            egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
            Default::default(),
        );
        let mut editor = EditorState {
            fit: false,
            zoom: 0.5,
            ..Default::default()
        };
        let mut document = transformed_document();
        let mut history = EditHistory::new(document.edit_state());
        let frame = context.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(240.0))),
                ..Default::default()
            },
            |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    editor.canvas(
                        ui,
                        &mut document,
                        &mut history,
                        &texture,
                        &mut Default::default(),
                        Rect::NOTHING,
                    )
                });
            },
        );
        let mesh = frame
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Mesh(mesh) if mesh.texture_id == texture.id() => Some(mesh),
                _ => None,
            })
            .expect("image UV mesh");
        let bounds = mesh.calc_bounds();
        assert!((bounds.width() - 120.0).abs() < 0.01);
        assert!((bounds.height() - 25.0).abs() < 0.01);
        assert!((bounds.center() - Pos2::new(120.0, 120.0)).length() < 0.01);
    }

    #[test]
    fn steps_number_automatically_and_keep_numbers_through_reordering_and_undo() {
        let mut document = transformed_document();
        document.annotations.clear();
        let original_image = document.image.clone();
        let mut editor = EditorState {
            tool: Tool::Step,
            ..Default::default()
        };
        let mut history = EditHistory::new(document.edit_state());
        editor.stamp_step(Point { x: 35.0, y: 45.0 }, &mut document, &mut history);
        editor.stamp_step(Point { x: 90.0, y: 90.0 }, &mut document, &mut history);
        assert!(editor.tool == Tool::Step);
        assert_eq!(
            document
                .annotations
                .iter()
                .map(|a| a.step_number)
                .collect::<Vec<_>>(),
            [1, 2]
        );
        editor.select(Some(1), &document);
        editor.step_number = 12;
        editor.step_diameter = 64.0;
        editor.text_color = [11, 22, 33, 255];
        editor.apply_inspector(&mut document, &mut history);
        editor.reorder(&mut document, &mut history, false);
        assert_eq!(document.annotations[0].step_number, 12);
        editor.stamp_step(Point { x: 140.0, y: 100.0 }, &mut document, &mut history);
        assert_eq!(document.annotations[2].step_number, 13);
        assert_eq!(
            interaction_bounds(&document.annotations[2]).size(),
            Vec2::splat(64.0)
        );
        assert_eq!(document.annotations[2].text_color, [11, 22, 33, 255]);
        assert!(std::sync::Arc::ptr_eq(&original_image, &document.image));
        assert!(history.undo(&mut document));
        assert_eq!(document.annotations.len(), 2);
        assert!(history.redo(&mut document));
        assert_eq!(document.annotations[2].step_number, 13);
    }

    #[test]
    fn step_limit_does_not_silently_add_duplicate_numbers() {
        let mut document = transformed_document();
        document.annotations = vec![annotation(AnnotationKind::Step)];
        document.annotations[0].step_number = crate::document::MAX_STEP_NUMBER;
        let before = document.edit_state();
        let mut history = EditHistory::new(before.clone());
        let mut editor = EditorState::default();
        editor.stamp_step(Point { x: 50.0, y: 60.0 }, &mut document, &mut history);
        assert_eq!(document.edit_state(), before);
        assert!(editor.image_error.as_ref().unwrap().contains("9999"));
        assert!(!history.can_undo());
    }

    #[test]
    fn step_corner_resize_remains_circular_and_number_edits_keep_off_canvas_position() {
        let step = annotation(AnnotationKind::Step);
        let resized = resized(&step, Handle::BottomRight, Point { x: 120.0, y: 60.0 });
        assert_eq!(interaction_bounds(&resized).size(), Vec2::splat(100.0));
        assert_eq!(resized.start, step.start);
        let mut document = transformed_document();
        let mut off_canvas = step;
        off_canvas.start.x = -20.0;
        off_canvas.end.x = 40.0;
        document.annotations = vec![off_canvas.clone()];
        let mut editor = EditorState::default();
        editor.select(Some(0), &document);
        let mut history = EditHistory::new(document.edit_state());
        editor.step_number = 18;
        editor.apply_inspector(&mut document, &mut history);
        assert_eq!(document.annotations[0].start, off_canvas.start);
        assert_eq!(document.annotations[0].end, off_canvas.end);
        assert_eq!(document.annotations[0].step_number, 18);
    }

    #[test]
    fn step_tool_stamps_successive_canvas_clicks_without_creating_a_drag_gesture() {
        let context = egui::Context::default();
        let texture = context.load_texture(
            "step clicks",
            egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
            Default::default(),
        );
        let mut editor = EditorState {
            tool: Tool::Step,
            fit: false,
            ..Default::default()
        };
        let mut document = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(200, 200)),
            annotations: Vec::new(),
            geometry: ImageGeometry::default(),
        };
        let mut history = EditHistory::new(document.edit_state());
        canvas_frame(
            &mut editor,
            &mut document,
            &mut history,
            &context,
            &texture,
            Vec::new(),
        );
        for at in [Pos2::new(60.0, 60.0), Pos2::new(150.0, 130.0)] {
            canvas_frame(
                &mut editor,
                &mut document,
                &mut history,
                &context,
                &texture,
                vec![
                    egui::Event::PointerMoved(at),
                    button_event(at, true),
                    button_event(at, false),
                ],
            );
            assert!(editor.gesture.is_none());
        }
        assert_eq!(document.annotations.len(), 2);
        assert_eq!(document.annotations[1].step_number, 2);
        assert!(history.undo(&mut document));
        assert_eq!(document.annotations.len(), 1);
    }

    #[test]
    fn callout_draws_a_bubble_and_pointer_as_one_editable_history_step() {
        let mut document = transformed_document();
        document.annotations.clear();
        let mut history = EditHistory::new(document.edit_state());
        let mut editor = EditorState::default();
        editor.activate_tool(Tool::Callout);
        editor.begin_gesture(Point { x: 20.0, y: 20.0 }, 1.0, &mut document);
        editor.update_gesture(Point { x: 100.0, y: 70.0 }, &mut document);
        editor.finish_gesture(&mut document, &mut history);
        let callout = &document.annotations[0];
        assert_eq!(callout.kind, AnnotationKind::Callout);
        assert_eq!(callout.text, "Callout");
        assert!(!interaction_bounds(callout).contains(point(callout.tail.unwrap())));
        assert_eq!(editor.tool, Tool::Callout);
        assert!(editor.focus_text);
        assert!(history.undo(&mut document));
        assert!(document.annotations.is_empty());
        assert!(!history.can_undo());
        assert!(history.redo(&mut document));
        editor.reconcile_selection(&document);
        editor.text = "Editable instructions".into();
        editor.text_color = [200, 210, 220, 255];
        editor.font_size = 18.0;
        editor.apply_inspector(&mut document, &mut history);
        assert_eq!(document.annotations[0].text, "Editable instructions");
        assert_eq!(document.annotations[0].font_size, 18.0);
        assert_eq!(document.annotations[0].text_color, [200, 210, 220, 255]);
    }

    #[test]
    fn callout_tail_moves_with_body_and_resizes_independently() {
        let callout = annotation(AnnotationKind::Callout);
        let moved = offset_annotation(&callout, Vec2::new(10.0, 15.0));
        assert_eq!(moved.start, Point { x: 30.0, y: 45.0 });
        assert_eq!(moved.tail, Some(Point { x: 60.0, y: 125.0 }));
        let outside = offset_annotation(&callout, Vec2::new(0.0, 100.0));
        assert_eq!(outside.tail.unwrap().y, 210.0);
        assert_eq!(outside.start.y, 130.0);
        let bubble = resized(&callout, Handle::BottomRight, Point { x: 100.0, y: 95.0 });
        assert_eq!(bubble.tail, callout.tail);
        let tip = resized(&callout, Handle::CalloutTail, Point { x: 150.0, y: 140.0 });
        assert_eq!(tip.start, callout.start);
        assert_eq!(tip.end, callout.end);
        assert_eq!(tip.tail, Some(Point { x: 150.0, y: 140.0 }));
    }

    #[test]
    fn new_markup_hits_and_tail_handles_follow_crop_rotation_and_nonuniform_resize() {
        let mut document = transformed_document();
        for kind in [
            AnnotationKind::Step,
            AnnotationKind::Callout,
            AnnotationKind::Highlighter,
        ] {
            document.annotations = vec![annotation(kind)];
            assert_eq!(
                hit_document_annotation(&document, Point { x: 50.0, y: 60.0 }, 1.0),
                Some(0)
            );
            if kind == AnnotationKind::Callout {
                let callout = &document.annotations[0];
                let triangle = render::callout_tail(callout);
                let centroid = from_pos(Pos2::new(
                    (triangle[0].x + triangle[1].x + triangle[2].x) / 3.0,
                    (triangle[0].y + triangle[1].y + triangle[2].y) / 3.0,
                ));
                assert!(!interaction_bounds(callout).contains(point(centroid)));
                assert_eq!(hit_document_annotation(&document, centroid, 1.0), Some(0));
                assert!(matches!(
                    hit_document_handle(callout, callout.tail.unwrap(), 1.0, &document),
                    Some(Handle::CalloutTail)
                ));
            }
        }
    }

    #[test]
    fn highlighter_opacity_is_editable_without_leaking_into_other_tools() {
        let mut editor = EditorState::default();
        editor.activate_tool(Tool::Highlighter);
        assert_eq!(editor.color, [255, 220, 0, 80]);
        let mut document = transformed_document();
        document.annotations =
            vec![editor.new_annotation(AnnotationKind::Highlighter, Point { x: 10.0, y: 20.0 })];
        document.annotations[0].end = Point { x: 60.0, y: 80.0 };
        let before = document.edit_state();
        let mut history = EditHistory::new(before.clone());
        editor.select(Some(0), &document);
        editor.color = [10, 200, 30, 120];
        editor.apply_inspector(&mut document, &mut history);
        assert_eq!(document.annotations[0].color, [10, 200, 30, 120]);
        editor.activate_tool(Tool::Arrow);
        assert_eq!(editor.color, [230, 66, 55, 255]);
        editor.activate_tool(Tool::Step);
        assert_eq!(editor.color[3], 255);
        editor.activate_tool(Tool::Callout);
        assert_eq!(editor.color[3], 255);
        editor.activate_tool(Tool::Highlighter);
        assert_eq!(editor.color, [10, 200, 30, 120]);
        assert!(history.undo(&mut document));
        assert_eq!(document.edit_state(), before);
    }

    #[test]
    fn callout_draft_text_is_used_when_drawing_and_stays_separate_from_plain_text() {
        let mut document = transformed_document();
        document.annotations.clear();
        let mut history = EditHistory::new(document.edit_state());
        let mut editor = EditorState::default();
        editor.activate_tool(Tool::Text);
        editor.text = "Plain annotation".into();
        editor.apply_inspector(&mut document, &mut history);
        editor.activate_tool(Tool::Callout);
        assert_eq!(editor.text, "Callout");
        editor.text = "Look here".into();
        editor.apply_inspector(&mut document, &mut history);
        editor.begin_gesture(Point { x: 20.0, y: 20.0 }, 1.0, &mut document);
        editor.update_gesture(Point { x: 100.0, y: 70.0 }, &mut document);
        editor.finish_gesture(&mut document, &mut history);
        assert_eq!(document.annotations[0].text, "Look here");
        editor.activate_tool(Tool::Text);
        assert_eq!(editor.text, "Plain annotation");
        editor.activate_tool(Tool::Callout);
        assert_eq!(editor.text, "Look here");
    }

    #[test]
    fn markup_inspectors_and_toolbar_render_at_minimum_window_size() {
        let context = egui::Context::default();
        let texture = context.load_texture(
            "markup layout",
            egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
            Default::default(),
        );
        for tool in [
            Tool::Step,
            Tool::Callout,
            Tool::Highlighter,
            Tool::Pen,
            Tool::Eraser,
        ] {
            let mut document = transformed_document();
            document.annotations[0] = annotation(tool.kind().unwrap_or(AnnotationKind::Freehand));
            let mut editor = EditorState::default();
            editor.activate_tool(tool);
            if tool != Tool::Eraser {
                editor.select(Some(0), &document);
            }
            let mut history = EditHistory::new(document.edit_state());
            let frame = context.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(980.0, 640.0))),
                    ..Default::default()
                },
                |context| {
                    egui::CentralPanel::default().show(context, |ui| {
                        editor.ui(
                            ui,
                            &mut document,
                            &mut history,
                            &texture,
                            &mut Default::default(),
                        );
                    });
                },
            );
            assert!(!frame.shapes.is_empty());
            assert!(!history.is_dirty(&document));
        }
    }

    fn stroke(points: &[(f32, f32)]) -> Annotation {
        let mut annotation = annotation(AnnotationKind::Freehand);
        annotation.text.clear();
        annotation.points = points.iter().map(|&(x, y)| Point { x, y }).collect();
        freehand::sync_bounds(&mut annotation);
        annotation
    }

    #[test]
    fn quick_pen_scribble_keeps_each_corner_and_one_undo() {
        let context = egui::Context::default();
        let texture = context.load_texture(
            "pen",
            egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
            Default::default(),
        );
        let mut document = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(200, 200)),
            annotations: vec![],
            geometry: ImageGeometry::default(),
        };
        let mut editor = EditorState {
            fit: false,
            ..Default::default()
        };
        editor.activate_tool(Tool::Pen);
        let mut history = EditHistory::new(document.edit_state());
        canvas_frame(
            &mut editor,
            &mut document,
            &mut history,
            &context,
            &texture,
            vec![],
        );
        let path = [
            Pos2::new(40.0, 40.0),
            Pos2::new(100.0, 40.0),
            Pos2::new(100.0, 100.0),
            Pos2::new(40.0, 100.0),
        ];
        canvas_frame(
            &mut editor,
            &mut document,
            &mut history,
            &context,
            &texture,
            vec![
                egui::Event::PointerMoved(path[0]),
                button_event(path[0], true),
                egui::Event::PointerMoved(path[1]),
                egui::Event::PointerMoved(path[2]),
                egui::Event::PointerMoved(path[3]),
                button_event(path[3], false),
            ],
        );
        assert_eq!(document.annotations.len(), 1);
        let samples = &document.annotations[0].points;
        assert_eq!(samples.len(), 4);
        assert_eq!(samples[0].y, samples[1].y);
        assert_eq!(samples[1].x, samples[2].x);
        assert_eq!(samples[2].y, samples[3].y);
        assert!(editor.tool == Tool::Pen);
        assert_eq!(editor.selected, Some(0));
        assert_eq!(document.annotations[0].stroke_width, 8.0);
        let after = document.edit_state();
        assert!(history.undo(&mut document));
        assert!(document.annotations.is_empty());
        assert!(!history.can_undo());
        assert!(history.redo(&mut document));
        assert_eq!(document.edit_state(), after);
    }

    #[test]
    fn pen_accepts_finger_and_stylus_contacts_as_one_editable_stroke() {
        // egui-winit translates both Windows pen and touch contacts into Touch
        // events plus a primary-pointer stream. Exercise that paired stream,
        // including PointerGone at lift-off; it must not duplicate a stroke.
        for force in [None, Some(0.65)] {
            let context = egui::Context::default();
            let texture = context.load_texture(
                "touch stroke",
                egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
                Default::default(),
            );
            let mut document = Document {
                image: std::sync::Arc::new(image::RgbaImage::new(200, 200)),
                annotations: vec![],
                geometry: ImageGeometry::default(),
            };
            let mut editor = EditorState {
                fit: false,
                ..Default::default()
            };
            editor.activate_tool(Tool::Pen);
            let mut history = EditHistory::new(document.edit_state());
            canvas_frame(
                &mut editor,
                &mut document,
                &mut history,
                &context,
                &texture,
                vec![],
            );
            for (phase, pos) in [
                (egui::TouchPhase::Start, egui::pos2(40., 40.)),
                (egui::TouchPhase::Move, egui::pos2(100., 70.)),
                (egui::TouchPhase::End, egui::pos2(140., 130.)),
            ] {
                let mut events = vec![
                    egui::Event::Touch {
                        device_id: egui::TouchDeviceId(1),
                        id: egui::TouchId(1),
                        phase,
                        pos,
                        force,
                    },
                    egui::Event::PointerMoved(pos),
                ];
                match phase {
                    egui::TouchPhase::Start => events.push(button_event(pos, true)),
                    egui::TouchPhase::End => {
                        events.push(button_event(pos, false));
                        events.push(egui::Event::PointerGone);
                    }
                    _ => {}
                }
                canvas_frame(
                    &mut editor,
                    &mut document,
                    &mut history,
                    &context,
                    &texture,
                    events,
                );
            }
            assert_eq!(document.annotations.len(), 1);
            assert_eq!(document.annotations[0].kind, AnnotationKind::Freehand);
            assert_eq!(document.annotations[0].points.len(), 3);
            assert_eq!(document.annotations[0].stroke_width, 8.);
            assert!(editor.gesture.is_none());
            assert!(history.undo(&mut document));
            assert!(document.annotations.is_empty());
            assert!(!history.can_undo());
        }
    }

    #[test]
    fn pen_dot_and_appearance_stay_editable_and_independent() {
        let mut document = transformed_document();
        document.annotations.clear();
        let mut history = EditHistory::new(document.edit_state());
        let mut editor = EditorState::default();
        editor.activate_tool(Tool::Pen);
        editor.color = [42, 80, 130, 190];
        editor.stroke_width = 13.0;
        editor.apply_inspector(&mut document, &mut history);
        editor.begin_gesture(Point { x: 60.0, y: 60.0 }, 1.0, &mut document);
        editor.finish_gesture(&mut document, &mut history);
        assert_eq!(
            document.annotations[0].points,
            vec![Point { x: 60.0, y: 60.0 }]
        );
        assert_eq!(document.annotations[0].color, [42, 80, 130, 190]);
        editor.activate_tool(Tool::Arrow);
        assert_eq!(editor.stroke_width, 4.0);
        assert_eq!(editor.color, [230, 66, 55, 255]);
        editor.activate_tool(Tool::Highlighter);
        assert_eq!(editor.color[3], 80);
        editor.activate_tool(Tool::Pen);
        assert_eq!(editor.stroke_width, 13.0);
        assert_eq!(editor.color, [42, 80, 130, 190]);
        editor.tool = Tool::Select;
        editor.select(Some(0), &document);
        editor.stroke_width = 21.0;
        editor.color = [90, 40, 15, 255];
        editor.apply_inspector(&mut document, &mut history);
        assert_eq!(document.annotations[0].stroke_width, 21.0);
        assert_eq!(document.annotations[0].color, [90, 40, 15, 255]);
        assert!(history.undo(&mut document));
        assert_eq!(document.annotations[0].stroke_width, 13.0);
    }

    #[test]
    fn eraser_splits_in_layer_order_with_one_undo_and_preserves_unaffected_objects() {
        let mut document = transformed_document();
        let rectangle = annotation(AnnotationKind::Rectangle);
        let mut untouched = stroke(&[(10.0, 130.0), (10.0, 130.0), (180.0, 130.0)]);
        untouched.start = Point { x: -5.0, y: -6.0 };
        untouched.text = "unused imported data".into();
        document.annotations = vec![
            rectangle.clone(),
            stroke(&[(0.0, 50.0), (200.0, 50.0)]),
            untouched.clone(),
            rectangle.clone(),
        ];
        let before = document.edit_state();
        let image = document.image.clone();
        let mut history = EditHistory::new(before.clone());
        let mut editor = EditorState {
            tool: Tool::Eraser,
            eraser_diameter: 10.0,
            ..Default::default()
        };
        editor.begin_gesture(Point { x: 80.0, y: 20.0 }, 1.0, &mut document);
        editor.update_gesture(Point { x: 80.0, y: 80.0 }, &mut document);
        editor.finish_gesture(&mut document, &mut history);
        assert_eq!(document.annotations.len(), 5);
        assert_eq!(document.annotations[0], rectangle);
        assert_eq!(document.annotations[1].points.last().unwrap().x, 73.0);
        assert_eq!(document.annotations[2].points[0].x, 87.0);
        assert_eq!(document.annotations[3], untouched);
        assert_eq!(document.annotations[4], rectangle);
        assert!(std::sync::Arc::ptr_eq(&document.image, &image));
        let after = document.edit_state();
        assert!(history.undo(&mut document));
        assert_eq!(document.edit_state(), before);
        assert!(!history.can_undo());
        assert!(history.redo(&mut document));
        assert_eq!(document.edit_state(), after);
    }

    #[test]
    fn no_op_erase_and_repeated_erase_do_not_add_history() {
        let mut document = transformed_document();
        document.annotations = vec![stroke(&[(10.0, 20.0), (10.0, 20.0), (180.0, 20.0)])];
        let mut history = EditHistory::new(document.edit_state());
        let mut editor = EditorState {
            tool: Tool::Eraser,
            eraser_diameter: 10.0,
            ..Default::default()
        };
        editor.begin_gesture(Point { x: 40.0, y: 100.0 }, 1.0, &mut document);
        editor.update_gesture(Point { x: 100.0, y: 100.0 }, &mut document);
        editor.finish_gesture(&mut document, &mut history);
        assert!(!history.can_undo());
        assert!(!history.is_dirty(&document));
        editor.begin_gesture(Point { x: 60.0, y: 20.0 }, 1.0, &mut document);
        editor.finish_gesture(&mut document, &mut history);
        let after = document.edit_state();
        editor.begin_gesture(Point { x: 60.0, y: 20.0 }, 1.0, &mut document);
        editor.finish_gesture(&mut document, &mut history);
        assert_eq!(document.edit_state(), after);
        assert!(history.undo(&mut document));
        assert!(!history.can_undo());
    }

    #[test]
    fn freehand_selection_movement_and_degenerate_resize_follow_geometry() {
        let mut document = transformed_document();
        let original = stroke(&[(20.0, 50.0), (80.0, 50.0)]);
        document.annotations = vec![original.clone()];
        assert_eq!(
            hit_document_annotation(&document, Point { x: 50.0, y: 50.0 }, 1.0),
            Some(0)
        );
        assert_eq!(
            hit_document_annotation(&document, Point { x: 50.0, y: 80.0 }, 1.0),
            None
        );
        let moved = offset_annotation(&original, Vec2::new(10.0, 20.0));
        assert_eq!(
            moved.points,
            vec![Point { x: 30.0, y: 70.0 }, Point { x: 90.0, y: 70.0 }]
        );
        for original in [
            original,
            stroke(&[(20.0, 30.0), (20.0, 90.0)]),
            stroke(&[(40.0, 40.0)]),
        ] {
            let resized = resized(&original, Handle::BottomRight, Point { x: 100.0, y: 100.0 });
            assert!(
                resized
                    .points
                    .iter()
                    .all(|p| p.x.is_finite() && p.y.is_finite())
            );
            assert!(resized.stroke_width.is_finite() && resized.stroke_width > 0.0);
            assert!(
                resized.points != original.points || resized.stroke_width != original.stroke_width
            );
        }
    }

    #[test]
    fn pen_budget_stops_without_creating_an_invalid_stroke() {
        let mut document = transformed_document();
        document.annotations = vec![stroke(&[(0.0, 0.0)])];
        document.annotations[0].points =
            vec![Point { x: 10.0, y: 10.0 }; crate::document::MAX_STROKE_POINTS];
        let mut editor = EditorState {
            tool: Tool::Pen,
            ..Default::default()
        };
        editor.gesture = Some(Gesture {
            kind: GestureKind::Draw(0),
            before: EditState::default(),
            origin: Point { x: 10.0, y: 10.0 },
            preview_geometry: None,
        });
        editor.update_gesture(Point { x: 20.0, y: 20.0 }, &mut document);
        assert_eq!(
            document.annotations[0].points.len(),
            crate::document::MAX_STROKE_POINTS
        );
        assert!(editor.image_error.is_some());
        document.annotations = vec![document.annotations[0].clone(); 4];
        editor.gesture = None;
        editor.begin_gesture(Point { x: 60.0, y: 60.0 }, 1.0, &mut document);
        assert_eq!(document.annotations.len(), 4);
        assert!(editor.gesture.is_none());
        assert!(editor.image_error.is_some());
    }

    #[test]
    fn escape_cancels_pen_and_eraser_gestures_without_history() {
        let context = egui::Context::default();
        let texture = context.load_texture(
            "cancel stroke",
            egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
            Default::default(),
        );
        for tool in [Tool::Pen, Tool::Eraser] {
            let mut document = Document {
                image: std::sync::Arc::new(image::RgbaImage::new(200, 200)),
                annotations: vec![stroke(&[(0.0, 50.0), (200.0, 50.0)])],
                geometry: ImageGeometry::default(),
            };
            let before = document.edit_state();
            let mut history = EditHistory::new(before.clone());
            let mut editor = EditorState {
                tool,
                fit: false,
                ..Default::default()
            };
            canvas_frame(
                &mut editor,
                &mut document,
                &mut history,
                &context,
                &texture,
                vec![],
            );
            let pos = Pos2::new(80.0, if tool == Tool::Pen { 110.0 } else { 70.0 });
            canvas_frame(
                &mut editor,
                &mut document,
                &mut history,
                &context,
                &texture,
                vec![egui::Event::PointerMoved(pos), button_event(pos, true)],
            );
            assert_ne!(document.edit_state(), before);
            canvas_frame(
                &mut editor,
                &mut document,
                &mut history,
                &context,
                &texture,
                vec![egui::Event::Key {
                    key: Key::Escape,
                    physical_key: Some(Key::Escape),
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
            );
            assert_eq!(document.edit_state(), before);
            assert!(!history.can_undo());
            assert!(editor.gesture.is_none());
            canvas_frame(
                &mut editor,
                &mut document,
                &mut history,
                &context,
                &texture,
                vec![button_event(pos, false)],
            );
        }
    }

    #[test]
    fn eraser_fragment_limit_is_atomic() {
        let mut document = transformed_document();
        document.annotations =
            vec![annotation(AnnotationKind::Rectangle); crate::document::MAX_ANNOTATIONS];
        document.annotations[0] = stroke(&[(0.0, 50.0), (200.0, 50.0)]);
        let before = document.edit_state();
        let mut editor = EditorState {
            tool: Tool::Eraser,
            eraser_diameter: 10.0,
            ..Default::default()
        };
        let mut history = EditHistory::new(before.clone());
        editor.begin_gesture(Point { x: 100.0, y: 50.0 }, 1.0, &mut document);
        editor.finish_annotation_gesture(&mut document, &mut history);
        assert_eq!(document.edit_state(), before);
        assert!(editor.image_error.is_some());
        assert!(!history.can_undo());
    }
}
