//! Tutorial text bundled with the app. Keep action names aligned with the UI.
use crate::appearance::{Icon, TileTone};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Chapter {
    Capture,
    Annotate,
    Recording,
    Customization,
}

impl Chapter {
    pub(super) const ALL: [Self; 4] = [
        Self::Capture,
        Self::Annotate,
        Self::Recording,
        Self::Customization,
    ];

    pub(super) fn presentation(self) -> (&'static str, Icon, TileTone) {
        match self {
            Self::Capture => ("Capture", Icon::Capture, TileTone::Blue),
            Self::Annotate => ("Annotate", Icon::Edit, TileTone::Teal),
            Self::Recording => ("Screen Recording", Icon::Video, TileTone::Clay),
            Self::Customization => ("Customization", Icon::Settings, TileTone::Violet),
        }
    }
}

pub(super) struct Step {
    pub(super) title: &'static str,
    pub(super) detail: &'static str,
}

pub(super) struct Lesson {
    pub(super) chapter: Chapter,
    pub(super) title: &'static str,
    pub(super) overview: &'static str,
    pub(super) steps: &'static [Step],
    pub(super) tip: Option<&'static str>,
    pub(super) show_shortcut: bool,
}

const fn step(title: &'static str, detail: &'static str) -> Step {
    Step { title, detail }
}

use Chapter::{Annotate, Capture, Customization, Recording};

pub(super) const LESSONS: &[Lesson] = &[
    Lesson {
        chapter: Capture,
        title: "Take your first screenshot",
        overview: "Capture a region, an application window, or an entire display.",
        steps: &[
            step(
                "Open Capture",
                "Choose Capture screen on Home or click Capture in the top bar. You can also click the Bediz icon in the macOS menu bar or Windows system tray to open Capture Now over your current app.",
            ),
            step(
                "Choose what to capture",
                "Use Region for a custom rectangle, Window for one application window, or Full screen for a display. Set the display first if you have more than one.",
            ),
            step(
                "Frame the shot",
                "Click Capture Now. Drag a region or click a highlighted window. In Region mode, drag the edges or corners to refine it. The 4× magnifier appears as you aim or adjust the region and hides when you release. Drag the dotted handle to move the toolbar. Double-click the handle to let Bediz position it again.",
            ),
            step(
                "Shape a region",
                "Draw a rectangle, then choose Shape on the floating toolbar. Choose Ellipse and Shift-drag a corner for a circle, or choose Lasso and trace inside the rectangle. Release to close the outline. If immediate capture is on, hold Shift as you release the original rectangle to edit it first.",
            ),
            step(
                "Confirm the capture",
                "Click Capture or press Enter. Press Esc to cancel or use the reset arrow to start the selection again. Full screen uses the whole selected display.",
            ),
            step(
                "Capture an angled area",
                "Draw a rectangle, choose Shape → Four corners and drag each corner into place. To level a slanted edge, choose Align → Auto-straighten. Click an edge in the preview to make it the top. Press Enter to capture with transparency around the outline.",
            ),
        ],
        tip: Some(
            "If macOS asks for access, allow Bediz in System Settings → Privacy & Security → Screen & System Audio Recording, then reopen the app if prompted.",
        ),
        show_shortcut: true,
    },
    Lesson {
        chapter: Capture,
        title: "Send to Editor or Clipboard",
        overview: "Set where the screenshot goes and how large the finished image should be.",
        steps: &[
            step(
                "Choose a destination",
                "In Capture options, use After capture → Editor to annotate your image or Clipboard to paste it into another app. The destination icon on the selection toolbar gives you the same choice.",
            ),
            step(
                "Set the output size",
                "Keep 100% for the original pixel dimensions. Choose 50% for an image with half the width and height. You can frame the screenshot at any output size.",
            ),
            step(
                "Capture and use the result",
                "With Editor selected, the capture opens ready to annotate. With Clipboard selected, return to your other app and paste. Find saved captures in Library and recent work in the Recents strip.",
            ),
        ],
        tip: Some(
            "For menus and transient UI, set a timer before starting. Turn on Include pointer only when the pointer is part of what you want to show.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Capture,
        title: "Capture several regions at once",
        overview: "Combine separate parts of the same display into one image with transparent gaps.",
        steps: &[
            step(
                "Start Multi-region capture",
                "In Capture, select Multi-region, choose a destination, and click Capture Now.",
            ),
            step(
                "Add and refine areas",
                "Drag in empty space to add a rectangle. Choose Shape for the selected region. Each region keeps its own outline. Drag a region to move it or its handles to resize it. Hold Command on Mac or Ctrl on Windows as you drag to add an overlapping region.",
            ),
            step(
                "Finish the composite",
                "Select a region and press Delete or use Remove to take it out. Choose Capture or press Enter when all the regions are ready.",
            ),
        ],
        tip: Some(
            "Each region keeps its position relative to the others. Use a format that supports transparency, such as PNG, to keep the gaps clear.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Capture,
        title: "Capture a scrolling page",
        overview: "Stitch a long web page, PDF, or other vertically scrolling view into one image.",
        steps: &[
            step(
                "Select a region or window",
                "In Region or Window mode, frame the content and leave the selection open. For a PDF, enable continuous scrolling in your PDF viewer.",
            ),
            step(
                "Keep a header or footer",
                "In Scroll Capture, use Single direction for a rectangular region. Under Keep headers and footers, choose Mark visually. Drag from the first moving row to the last. Check the shaded header and footer, then choose Apply. Bediz includes each shaded strip once.",
            ),
            #[cfg(not(mac_app_store))]
            step(
                "Let Bediz scroll",
                "Open Scroll Capture beside Capture. In Auto, choose Down or Up and click Start. Balanced is the default speed. Use Precise for slow pages or Fast for one-way scrolling. All three keep the original resolution. On Mac, allow Accessibility access. If the page doesn't move, choose Switch to Manual while paused.",
            ),
            step(
                "Scroll by hand",
                if cfg!(mac_app_store) {
                    "Open Scroll Capture, choose Vertical and click Start manual capture. Scroll down in small steps, keeping about half of the previous view visible."
                } else {
                    "To scroll yourself, open Scroll Capture, choose Manual and Vertical, then click Start manual capture. Scroll down in small steps with about half of the previous view visible. For a window with separate panes, scroll each one down in turn."
                },
            ),
            step(
                "Correct a repeated strip",
                "Turn on Review joins before saving in Scroll Capture. After Done, choose Rows or Columns. Select a join with Previous or Next, or click the image to inspect it. Set Remove in pixels, check After and choose Trim strip. Use Undo trim to retry. Save trimmed applies all trims. Keep original skips them. Missing content needs a fresh capture.",
            ),
            step(
                "Keep the result",
                "Review the preview and click Done. If Bediz only collected the initial view, choose Resume to keep scrolling or Keep visible area to save the current result.",
            ),
        ],
        tip: Some(
            "Turn off Capture immediately after selection before starting. That gives you time to choose scrolling capture from the toolbar.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Capture,
        title: "Scroll horizontally",
        overview: "Stitch a horizontally scrolling spreadsheet, diagram, or timeline into one image.",
        steps: &[
            step(
                "Frame the content",
                "Select a rectangular region or window, then open Scroll Capture beside Capture.",
            ),
            step(
                "Mark fixed columns",
                "For a region, use Single direction. Choose a horizontal direction and select Mark visually under Keep side columns. Draw around the moving columns or pull the handles inward from the left and right. Choose Apply when the pinned columns are shaded.",
            ),
            #[cfg(not(mac_app_store))]
            step(
                "Let Bediz pan",
                "In Auto, choose Left or Right, pick a speed and click Start. Fast locks the direction. Use Pause to stop moving, Resume to continue or Switch to Manual to take over.",
            ),
            step(
                "Pan by hand",
                if cfg!(mac_app_store) {
                    "Choose Horizontal and click Start manual capture. Pan left or right with about half of the previous view visible."
                } else {
                    "To pan yourself, choose Manual and Horizontal, then click Start manual capture. Move left or right in small steps. Keep about half of the previous view visible and watch the preview grow."
                },
            ),
            step(
                "Check the preview and finish",
                "If you drift up or down, return to the last matched rows. If Bediz paused, return to the last matched view and choose Resume. Choose Done to keep the preview.",
            ),
        ],
        tip: Some(if cfg!(mac_app_store) {
            "Include the column letters or filled cells and scroll horizontally, keeping the same rows visible."
        } else {
            "For a spreadsheet, include the column letters or filled cells. On Mac, granting Bediz Accessibility access in System Settings lets it use the selected app’s scrollbar when available."
        }),
        show_shortcut: false,
    },
    Lesson {
        chapter: Capture,
        title: "Capture a spreadsheet with Panorama",
        overview: "Combine a wide, tall area into one full-resolution image.",
        steps: &[
            step(
                "Start at the upper left",
                "In Region mode, draw a rectangle around the cells. Include useful labels and keep scrollbars and the ribbon outside. Open Scroll Capture and choose Panorama to extend your selection both across and down.",
            ),
            step(
                "Keep frozen rows and columns",
                "If the sheet has frozen panes, choose Mark visually and draw around the cells that move. Check all four shaded edges, then choose Apply. Fine-tune lets you adjust each edge in pixels. Uncheck the option to ignore the marks.",
            ),
            step(
                "Set the right edge",
                if cfg!(mac_app_store) {
                    "Choose Start panorama and scroll right in small steps. Choose Set right edge when the last column you want is visible."
                } else {
                    "Choose Start panorama. Auto scrolls right for you. In Manual, scroll right in small steps. Choose Set right edge when the last column you want is visible."
                },
            ),
            step(
                "Follow the preview",
                "The width is now fixed. The arrow points down, then back across the sheet. In Manual, follow each arrow and keep at least half of the previous area visible.",
            ),
            step(
                "Finish at the last row",
                "Choose Finish when the last row you want is visible. Bediz stops extending the height. In Manual, follow any remaining sideways arrow to complete the last pass. The image saves when the full rectangle is covered.",
            ),
        ],
        tip: Some(
            "Repeated or blank cells can be hard to match. Include distinct values or row and column headings, and keep the sheet at the same zoom.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Capture,
        title: "Extract text from the screen",
        overview: "Copy text from a screenshot, scanned page, or an app that prevents normal text selection.",
        steps: &[
            step(
                "Frame the text",
                "Open Capture, choose Text, and click Capture Now. Drag around the lines you need. Use Copy text to start recognition.",
            ),
            step(
                "Review the result",
                "Check the recognized words and punctuation, especially small text, columns, and names. Select a portion of the result or copy it all for use in another app.",
            ),
            step(
                "Read text in an existing image",
                "In Editor, choose Select and drag a region around the text. Use Extract text in the selection controls or in the canvas context menu. With no region selected, the action reads the whole visible image.",
            ),
        ],
        tip: Some(
            "Recognition runs on your device. On Windows, recognition languages come from the installed Windows language capabilities.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Capture,
        title: "Collect screenshots in an album",
        overview: "Build a walkthrough, contact sheet, or project record as you capture.",
        steps: &[
            step(
                "Create an album",
                "Open Albums → New album. Enter a name, choose a template, and review its layout preview. Click Create album.",
            ),
            step(
                "Make it available during capture",
                "Open an album and turn on Show in capture list, or hover over its cover and click Accept captures. Keep as many albums ready as you like. Choose one destination for each capture.",
            ),
            step(
                "Send the next capture there",
                "In the still-capture toolbar, open the destination menu and select the album by name. You can also click Use as capture destination on the album cover.",
            ),
            step(
                "Move images",
                "Select projects in Library or Recents and choose Move to Album. Albums hidden from the capture list are still available here. Pick an existing album or choose New album, name it and select a template. Double-click an album to review the move, then confirm. Use Undo move to reverse it. To return images later, select them in the album, choose Move to Library and confirm.",
            ),
            step(
                "Manage the collection",
                "Open the album to title or reorder entries, edit a capture, or add another image. Use Export PDF to share the album. Click Pause accepting captures on the album cover when you want to stop collecting.",
            ),
        ],
        tip: Some(
            "Find your albums in Albums and Recents. Step Recorder walkthroughs also appear in Library → Step Captures.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Capture,
        title: "Record a walkthrough",
        overview: "Build an editable walkthrough from clicks or choose each screenshot yourself.",
        steps: &[
            step(
                "Set up",
                "Choose Step Recorder in Home or Capture. Name the album, select a display and hide private information. Start recording gives you three seconds to switch apps.",
            ),
            step(
                "Walk through the task",
                "Choose On click for numbered markers. In Manual, only Add step takes a screenshot. Add step works in either mode and leaves the image unmarked. Use a short delay to let menus open. Wait for the step count before continuing. Pause cancels a pending delay.",
            ),
            step(
                "Finish and review",
                "Choose Done. To reopen the walkthrough, double-click it in Library → Step Captures. Open any step to adjust its marker and highlight. Add titles, check the order and export the album as PDF.",
            ),
        ],
        tip: Some(
            "Each step includes the entire chosen display. Pause before entering personal details and check every step before sharing.",
        ),
        show_shortcut: true,
    },
    Lesson {
        chapter: Annotate,
        title: "Reuse styles and images",
        overview: "Keep frequently used styles and build a composition from several captures.",
        steps: &[
            step(
                "Save a favorite",
                "Choose a tool or select an object. Open the Editor star and save its style. Pick a saved style to draw again. Use the X beside a favorite to remove it.",
            ),
            step(
                "Add a layer",
                "Drag an image or project from Recents onto the canvas. A project arrives as one image of the visible layers. Undo removes the new layer and any canvas growth together.",
            ),
            step(
                "Set your defaults",
                "In Settings → Tools, control automatic expansion and preview transparent areas against a color. Assign a single letter under Tool shortcuts. Use Command+K on Mac or Ctrl+K on Windows to search commands.",
            ),
            step(
                "Export a copy",
                "Open Save As and choose an export preset. Check the format and dimensions before saving.",
            ),
        ],
        tip: Some("A favorite remembers appearance. It does not save the words in a text box."),
        show_shortcut: false,
    },
    Lesson {
        chapter: Annotate,
        title: "Add arrows, text, and other marks",
        overview: "Turn a screenshot into an explanation with editable artwork.",
        steps: &[
            step(
                "Open an image in Editor",
                "Capture to Editor, open an image from Home, or use File → Open Project to pick up existing work.",
            ),
            step(
                "Draw an arrow or shape",
                "Pick Arrow or Shapes and drag to draw. With the object selected, choose Rotate arrow or Rotate shape in the floating toolbar, or use Rotate in Styles. Drag the slider or type an angle. For a connected arrow, detach the endpoints first. For a 3D shape, use Tilt to look from above or below, and Turn to see another side. Reset restores the starting view.",
            ),
            step(
                "Set the border and fill",
                "Select a shape and open Styles. Border and Fill each have their own color and opacity. Choose Outline for an empty shape or Solid for one color. Open Custom color for recent swatches. For a gradient, choose a direction preview and click a color dot to edit it. Use + or − for two to four colors. For a texture, choose a pattern and edit its two colors.",
            ),
            step(
                "Add a caption or callout",
                "Pick Text and click where the caption belongs, or drag a Callout for text with a pointer. Click the active tool again to finish typing and return to Select. Double-click existing text to continue typing at the end.",
            ),
            step(
                "Style a word or phrase",
                "Drag across the words while editing. Use Aa for font, size, bold, italic or underline. Choose the color swatch to change the highlighted words. With no text highlighted, these controls apply to the whole box. Alignment always applies to the whole box.",
            ),
            step(
                "Point out a sequence",
                "Use Step to place numbered markers and Highlight to make an area stand out. Change size, line width, fill, or color with the floating controls or the Styles panel.",
            ),
        ],
        tip: Some(
            "Hover an icon to see its name. If a tool is missing from the main ribbon, look under More tools.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Annotate,
        title: "Select objects or edit a region",
        overview: "Use one Select tool for object selection and pixel-area edits.",
        steps: &[
            step(
                "Click an object",
                "Click an annotation to select it. Drag the object to move it or use its handles to resize or reshape it. Shift-click adds or removes an object from the selection.",
            ),
            step(
                "Select all annotations",
                "Press Command+Shift+A on Mac or Ctrl+Shift+A on Windows to select every annotation on the canvas. You can also right-click and choose Select → Select all annotations. Leave out Shift to select the whole image.",
            ),
            step(
                "Drag a pixel selection",
                "Choose Select and drag a rectangle from the canvas or its margin. In Properties, choose Ellipse for an oval or Lasso for a freehand outline. Hold Shift while dragging an ellipse to make a circle.",
            ),
            step(
                "Select a polygon",
                "Choose Polygon and click each corner. Click the first point, double-click the last point or press Enter to finish. Backspace removes the last point and Escape cancels.",
            ),
            step(
                "Choose which layers it affects",
                "Open the stack icon on the selection toolbar. Visible image uses the visible composition. Active layer targets one layer. Choose layers lets you check specific layers.",
            ),
            step(
                "Move, copy, or clear the area",
                "Drag inside the region to move it, or use the context menu to copy, cut, or delete it. Review the selected scope first when working across several layers.",
            ),
        ],
        tip: Some(
            "Paste text to create an editable text object. Paste an image while editing to place it as its own image layer.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Annotate,
        title: "Arrange and group layers",
        overview: "Organize overlapping text, drawings, privacy effects, and images.",
        steps: &[
            step(
                "Open Layers",
                "Click Properties in the editor toolbar, then the Layers icon in the panel header. Click a row to select its object. Use the eye to hide it and the lock to protect it from edits.",
            ),
            step(
                "Find a covered object",
                "Right-click where objects overlap and open Layers at this point. Choose a layer by name or use the arrows beside it to change its order.",
            ),
            step(
                "Change the stack order",
                "Right-click an object and open Arrange & Layers, or use the Layer order icon on the selected object. Move backward or forward shifts it by one position. Send to back or Bring to front moves it to an end of the stack.",
            ),
            step(
                "Group related objects",
                "Shift-click the objects or their layer rows, then click Group in Layers. Expand the group to edit a member on its own, or select the group and choose Ungroup to separate it.",
            ),
            step(
                "Line up objects",
                "With Snap to guides on, drag an object or group near another edge or center. Magenta lines show the match. Two equal spans show when the gaps on either side match. Hold Option on Mac or Alt on Windows to move freely.",
            ),
        ],
        tip: Some(
            "Arrange can align or distribute multiple objects. Click the Layers info icon for the grouping and layer controls at a glance.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Annotate,
        title: "Hide details and clean up the image",
        overview: "Use a privacy effect, recolor a background, or adjust the image itself.",
        steps: &[
            step(
                "Find faces and sensitive text",
                "Open a capture in Editor. Choose Blur and click Find private details in Properties. To scan a smaller area, draw a Select rectangle and choose Find private details from the canvas context menu. Run the scan, review the suggestions, and apply Blur or Solid cover to the checked items.",
            ),
            step(
                "Cover private information",
                "Choose Blur or Pixelate and drag over the part to cover. Increase the effect strength and check the result at full size. For text or numbers that must be fully hidden, cover them with an opaque shape and inspect the flattened output.",
            ),
            step(
                "Recolor a connected area",
                "Choose Fill, pick a color, then click the area. Adjust the edge controls to include similar nearby colors or get a smoother boundary.",
            ),
            step(
                "Remove a background",
                if cfg!(target_os = "macos") {
                    "Choose Fill → Keep subject to separate subjects from a photo on your Mac. For flat backgrounds, use Match edges and adjust Tolerance. To limit the change, select an area first. Run either method again on the selected fill to refine it. Export as PNG to keep transparency."
                } else {
                    "Choose Fill → Match edges to remove background colors connected to the border. To limit the change, select an area first. Adjust Tolerance and click Match edges again to refine the selected fill. Export as PNG to keep transparency."
                },
            ),
            step(
                "Crop or resize the composition",
                "Use Image beside Properties for Crop, Resize image, Canvas size, rotate, and flip. Crop sets the visible area. Canvas size changes its bounds. Resize image scales the output pixels.",
            ),
            step(
                "Apply a finishing effect",
                "Open Quick Effects in Properties. Apply a border, shadow, or edge style and adjust it in the panel.",
            ),
        ],
        tip: Some(
            "Share a flattened copy when the image contains private details. An editable project retains source pixels and lets someone remove its annotations and effects.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Annotate,
        title: "Save an editable project and share a copy",
        overview: "Keep the original and all its annotations together, then export the result you want to share.",
        steps: &[
            step(
                "Save your work",
                "Choose File → Save Project, or press Command+S on Mac or Ctrl+S on Windows. The .myimage project keeps the original pixels, editable annotations, and image adjustments together.",
            ),
            step(
                "Export a copy",
                "Use File → Save As and choose a format. PNG preserves transparency, JPEG is useful for photos or smaller files, and PDF works for a document handoff.",
            ),
            step(
                "Open the project again",
                "Use File → Open Project or find it in Library or Recents. To print the current result, use File → Print.",
            ),
        ],
        tip: Some(
            "Use App menu → Recover unfinished work for a recovery copy after an interrupted session. Save it as a project when you are ready to keep it.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Recording,
        title: "Record a window or display",
        overview: "Record an app demonstration or a full-screen walkthrough as an MP4.",
        steps: &[
            step(
                "Open video capture",
                "Choose Record video on Home or Video in Capture. Select Window to limit the recording to an app, or Full screen to record one display.",
            ),
            step(
                "Choose the source",
                "Start the capture setup. For Window, pick a preview in the window chooser and click Use window. For Full screen, confirm that the intended display is selected.",
            ),
            step(
                "Check your settings and start",
                "Use Recording options for quality, frame rate, audio, countdown, and maximum duration. Click Record when the frame and sources are ready.",
            ),
            step(
                "Pause, resume, or save",
                "Use the recording controls to pause and resume the same recording. Stop and save opens the finished recording in Bediz. The source MP4 is saved in the Recordings folder under your storage location.",
            ),
        ],
        tip: Some(
            "Close or move sensitive windows and silence notifications before capturing a full display.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Recording,
        title: "Record multiple windows together",
        overview: "Show up to four windows in one recording and adjust how each is framed.",
        steps: &[
            step(
                "Choose 2–4 windows",
                "In Video capture, select 2–4 windows. Choose the window previews from the picker. Use the title filter if the list is long.",
            ),
            step(
                "Arrange the composite",
                "Click Arrange windows. Preview the grid, side-by-side, or stacked layout. Adjust each window’s framing, detail, and pointer visibility in the arrangement panel.",
            ),
            step(
                "Review and record",
                "Check each preview. Configure the recording’s audio and quality, then click Record. Stop and save when finished.",
            ),
        ],
        tip: Some("Keep all selected windows open throughout the recording."),
        show_shortcut: false,
    },
    Lesson {
        chapter: Recording,
        title: "Set quality, frame rate, and audio",
        overview: "Choose settings that fit the content, expected recording length, and available storage.",
        steps: &[
            step(
                "Set picture quality and frame rate",
                "Open Recording options. Choose a quality preset and set the frame rate. 30 fps suits most walkthroughs. Pick a higher preset or enter a custom rate for motion. Bediz can fall back to 30 fps when the requested rate is unavailable.",
            ),
            step(
                "Pick an audio source",
                "Choose Off, System audio for computer sound, or Microphone for your voice. With audio on, use the quality controls to adjust the bitrate and sample rate. On Mac, Microphone mode also offers noise reduction.",
            ),
            step(
                "Set a countdown and time limit",
                "Use the countdown to give yourself time to prepare before the recording starts. Set Maximum recording time to cap the length.",
            ),
            step(
                "Check expected size",
                "Choose a recording target to see the estimated MP4 size and free space. If space is tight, shorten the duration, use a lower quality, or choose a different storage folder.",
            ),
        ],
        tip: Some(
            "Make a short test recording when changing microphone or audio settings. Play it back in Bediz and check the sound before a longer session.",
        ),
        show_shortcut: false,
    },
    #[cfg(target_os = "macos")]
    Lesson {
        chapter: Recording,
        title: "Add a presenter camera",
        overview: "Preview your camera and place it over the screen recording.",
        steps: &[
            step(
                "Open Presenter camera",
                "During video setup, click the camera icon. Turn on Include presenter camera and allow Camera access if macOS asks.",
            ),
            step(
                "Frame your camera",
                "Check Live preview. Set the size and choose a corner, or choose free position and drag the bubble inside the target. Turn on Mirror camera if you prefer the mirrored view.",
            ),
            step(
                "Verify the result",
                "Start a short recording, then play it in Bediz. Check that the bubble stays clear of menus or other important content.",
            ),
        ],
        tip: Some(
            "You can turn off the presenter camera in the setup panel before starting another recording.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Recording,
        title: "Open a video and annotate a frame",
        overview: "Add Bediz arrows, text, shapes, and other editable marks to a timed section of a video.",
        steps: &[
            step(
                "Open the footage",
                "Use Home → Open video and select an MP4 or MOV, or pick a recording from Library or Recents. Play it in Bediz, then pause and position the playhead at the moment you want to mark up.",
            ),
            step(
                "Annotate the reference frame",
                "Click Annotate This Frame. Bediz opens a locked reference frame in the Editor. Add and position your artwork over it with the regular annotation tools.",
            ),
            step(
                "Set how long the annotations appear",
                "Set Duration, then click Send to Video. The overlay starts at the frame’s time and stays visible for the duration you set.",
            ),
            step(
                "Reopen and revise it",
                "Select the overlay in the timeline’s annotation list and choose Edit annotation. Change the original objects in the frame editor. Send to Video updates the same overlay and keeps its timing unless you change the duration.",
            ),
        ],
        tip: Some(
            "Save a Video Project to keep the overlays editable. Keep the source video files with the project.",
        ),
        show_shortcut: false,
    },
    #[cfg(target_os = "macos")]
    Lesson {
        chapter: Recording,
        title: "Cut clips and add title pages",
        overview: "Use the timeline to remove pauses, rearrange sections, and insert title or information pages.",
        steps: &[
            step(
                "Position the playhead precisely",
                "Scrub in the player or type a time into Playhead. Use Back 1 ms and Forward 1 ms for fine changes to the time. The image displayed is the video frame at that time.",
            ),
            step(
                "Cut a range or split a clip",
                "Mark the range start and end, then choose Cut, Copy, or Delete range. To move or repeat a range, move the playhead and use Paste range at playhead. Use Split at playhead to make two clips.",
            ),
            step(
                "Share just one section",
                "Mark the start and end. Open the three dots for Range and clip actions. Export marked range creates a separate movie. You can also keep or repeat the range or move the selected clip earlier or later.",
            ),
            step(
                "Insert a designed page or a freeze frame",
                "Use Add page to place a page at the beginning, at the playhead, after a clip, or at the end. Pick a design, enter text or add an image, then set its duration. Use Freeze frame to hold the current video image for a set time.",
            ),
            step(
                "Finish the timing",
                "Select a clip or page and open Edit clip or page to adjust its transition. For clips with audio, you can also set fade-in and fade-out times. Use Add annotation and choose Spotlight to direct attention, then preview the result.",
            ),
        ],
        tip: Some(
            "Use short title and end pages, then give an information page enough time to read each line before it advances.",
        ),
        show_shortcut: false,
    },
    #[cfg(target_os = "windows")]
    Lesson {
        chapter: Recording,
        title: "Trim and split clips",
        overview: "Use the Windows timeline to trim a recording or remove an unwanted section.",
        steps: &[
            step(
                "Find the cut point",
                "Pause the video and position the playhead. Select the clip that contains the point you want to edit.",
            ),
            step(
                "Trim or split",
                "Use Trim start to playhead or Trim end to playhead to shorten that clip. Use Split at an interior point to make two clips.",
            ),
            step(
                "Export a section",
                "Use Range → Mark start and Mark end at two playhead positions. Export marked range creates a separate MP4. You can also export the selected clip, keep only the range or undo a clip edit.",
            ),
            step(
                "Remove an unwanted section",
                "Split on both sides of the section, select its clip, and click Remove selected clip. Use Quick Preview to check ten seconds near the playhead in longer videos. Use Full Preview or Preview Edits to watch the entire edit.",
            ),
        ],
        tip: Some("Use Show Source to return from the rendered preview to the editable timeline."),
        show_shortcut: false,
    },
    #[cfg(target_os = "macos")]
    Lesson {
        chapter: Recording,
        title: "Create subtitles or copy a transcript",
        overview: "Use macOS 26 or later to turn speech into timed text on your device.",
        steps: &[
            step(
                "Open Auto Subtitles",
                "With a video in the timeline, click Auto Subtitles. English is the default. Choose another supported language and download its speech model when prompted.",
            ),
            step(
                "Generate and review the text",
                "Start recognition and check the resulting captions against the recording. Correct missed words and timing before using the captions.",
            ),
            step(
                "Use the result",
                "Choose Add to Timeline to place the captions in the edit. Copy the transcript for notes or save an SRT file for use in other players. When exporting the movie, choose whether to include the subtitles.",
            ),
        ],
        tip: Some("Clear speech and a quiet recording make captions easier to review."),
        show_shortcut: false,
    },
    Lesson {
        chapter: Recording,
        title: "Save and export a video",
        overview: "Save the editing project first, then render a video for playback or sharing.",
        steps: &[
            step(
                "Keep the editable project",
                "Use Save Video Project to save the timeline and frame annotations in a .bedizvideo file. Keep the original recordings or imported clips available so the project can reopen them. The 128 MB project limit includes embedded images and frame annotations. Your source recording and exported video can be larger.",
            ),
            #[cfg(target_os = "macos")]
            step(
                "Choose export settings",
                "Click Export video. Choose a size preset or enter custom dimensions, then set the available video and audio options. Select subtitle output if your project has captions.",
            ),
            #[cfg(target_os = "windows")]
            step(
                "Review and export",
                "After checking your edits, choose Export MP4 below the video beside Annotate This Frame. Even after Quick Preview, export includes the entire edited timeline. Choose a folder and a new filename ending in .mp4. Bediz keeps the original file.",
            ),
            step(
                "Check the final file",
                "Play the result end to end. Check audio volume, annotations, and the transitions or cuts before sending the file.",
            ),
        ],
        tip: Some(
            "Use the project when you expect to revise the video. Use the exported file when someone needs to play the finished result.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Customization,
        title: "Adjust the look and interface size",
        overview: "Choose an appearance and a control size that are comfortable on your display.",
        steps: &[
            step(
                "Open Settings",
                "Open the Calico menu in the bottom-right corner and choose Settings → Workspace. Pick Daylight, Night Studio or Linen. You can use any Editor toolbar with each theme.",
            ),
            step(
                "Scale the interface",
                "On the Workspace tab, find Interface size. Try Medium and adjust from there. The controls and labels change size. Use canvas zoom to enlarge the image itself.",
            ),
            step(
                "Explore the other tabs",
                "Use Tools for icons and the pointer, Capture for the Capture Now theme and startup, and Library for browsing layouts and Trash confirmation. Changes apply immediately. Click Done to return to your work.",
            ),
            step(
                "Arrange your captures by date",
                "In Settings → Library → Date groups, choose Framed days, Slim bands or Date rail for Gallery Cards, Classic and albums. Click a date to fold or unfold it. Use its checkbox to select the whole day. To resize thumbnails, drag the Library slider or pinch over the grid in Library or an album’s Browse by date view. Spread two fingers to enlarge thumbnails or pinch them together to shrink them.",
            ),
        ],
        tip: Some(
            "For a five-second surprise, choose Play with Calico in the Calico menu. Open the filmstrip beside it to pick a favorite animation. Press Esc to stop early.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Customization,
        title: "Customize the toolbar and Properties panel",
        overview: "Keep frequently used tools within reach and place the inspector where you work best.",
        steps: &[
            step(
                "Switch toolbar styles",
                "Open More tools → Toolbar options in any layout. Choose a preview to switch styles. The same styles are available in Settings → Workspace.",
            ),
            step(
                "Place the toolbar",
                "Drag the More tools button to move Magnetic Dock or Floating Dock, or click it and use the arrow keys. Magnetic Dock snaps to an edge. You can also choose an edge in Toolbar options. Floating Dock stays where you drop it. Reset position returns the current dock to its starting point.",
            ),
            step(
                "Make room for your image",
                "Focus Dock hides while you work. Hover over or tap the bottom tab to show the tools again. Choose Classic for the original toolbar placement in Daylight, Night Studio or Linen.",
            ),
            step(
                "Choose toolbar tools",
                "Open the toolbar options and choose Customize toolbar. Check a tool to add it or uncheck it to remove it. You can still use removed tools from More tools.",
            ),
            step(
                "Change the order",
                "Use the up and down arrows beside a tool to move it earlier or later. Close the panel to return to the Editor.",
            ),
            step(
                "Set up Properties",
                "Use Properties in the editor toolbar to show or hide the panel. Its header icons switch between Styles, Layers, Presets, and Quick Effects. Unpin it and drag the header grip to float it, or pin it to dock it on the right.",
            ),
            step(
                "Show or hide panel tips",
                "Click the info icon beside Selection, Layers, Presets or Quick Effects for tips. Choose Hide all panel info icons to hide all four. Turn them back on in Settings → Workspace → Show panel info icons.",
            ),
        ],
        tip: Some(
            "Hide the Recents strip using its toggle when you want more canvas space. Turn it back on to switch between recent projects.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Customization,
        title: "Browse Recents and undo a deletion",
        overview: "Find a capture, check it at a larger size, and recover files you just moved to Trash.",
        steps: &[
            step(
                "Create a Smart album",
                "Choose Smart albums in Library or Albums, then New smart album. Give it a name and combine rules such as favorite videos from the last 30 days. Save and view opens the matching Library files. Edit rules to change the results. Removing rules leaves all files in place.",
            ),
            step(
                "Filter the Library",
                "Under Collections, choose All files, Images, Videos, Step Captures or Favorites. Images includes editable projects. Each Step Recorder walkthrough counts as one item. Choose a capture date or search to narrow the results.",
            ),
            step(
                "Filter the strip",
                "Use the icons beside Refresh to show images, videos, albums, or favorites. Choose All to see everything again. Press Esc in the strip to clear your selection and keep the current file open. Changing filters also clears the selection.",
            ),
            step(
                "Select a range",
                "Click a thumbnail and hold Shift. Left and Right extend the selection one thumbnail at a time in Recents, Library and albums. In Library and an album’s Browse by date view, Up and Down move the end of the selection by one row. Reverse direction to shrink the range or press Esc to clear it.",
            ),
            step(
                "Take a Quick Peek",
                "Hover over a thumbnail in Recents, Library, or Albums and hold Space. Move to another thumbnail to compare. Release Space to return. Videos show a still frame.",
            ),
            step(
                "Recover a deleted file",
                "After moving files to Trash, click Undo delete in the status bar within 20 seconds. In Library you can also press Command+Z on Mac or Ctrl+Z on Windows. After that, open Library → Recently deleted to restore an earlier batch during this session. Bediz retains up to 50 earlier files in complete batches. If the filename is in use, move the other file aside and retry.",
            ),
        ],
        tip: Some(
            "Undo restores the most recent batch to its original folders. The system Trash or Recycle Bin keeps its copy.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Customization,
        title: "Make reusable annotation presets",
        overview: "Save a favorite callout, label, or set of marks and insert editable copies in other projects.",
        steps: &[
            step(
                "Prepare your artwork",
                "Make the annotation or group you want to reuse. Set its colors, text, and size, then select it on the canvas or in Layers.",
            ),
            step(
                "Save the preset",
                "Open Properties → Presets, choose Save selection as preset, and give it a recognizable name.",
            ),
            step(
                "Use it in another project",
                "Open the destination image. In Presets, double-click the saved item or select it and click Insert preset. Move or edit the inserted copy as needed.",
            ),
        ],
        tip: Some(
            "Quick styles apply a built-in look to an object. Presets insert a saved annotation or group with its contents and appearance.",
        ),
        show_shortcut: false,
    },
    Lesson {
        chapter: Customization,
        title: "Change the hotkey and stay ready for capture",
        overview: "Choose a comfortable shortcut and keep capture available while you work in other apps.",
        steps: &[
            step(
                "Edit the shortcut",
                "Open Capture or the Capture Now panel, then click the shortcut shown beside or below Capture Now. Choose the modifiers and key you want, then save.",
            ),
            step(
                "Try it in another app",
                "Switch to the app you want to capture and press the shortcut. Esc cancels an open selection. If Bediz is finishing a file operation, it queues the capture. If the shortcut is already taken, choose another combination or start from the menu bar or tray icon.",
            ),
            step(
                "Keep Bediz available",
                "Use Keep ready in background on Capture or Background in the Calico menu. To have Bediz ready after signing in, open Settings → Capture and enable Start Bediz at login.",
            ),
        ],
        tip: Some(
            "Quick start & shortcuts in the calico App menu shows the common editor shortcuts.",
        ),
        show_shortcut: true,
    },
    Lesson {
        chapter: Customization,
        title: "Search inside captures and compare duplicates",
        overview: "Choose the scan icon in Library, Albums or an open album to search that collection.",
        steps: &[
            step(
                "Search inside",
                "Enter words visible in a capture and choose Search. Bediz reads Library projects or album entries on this device and highlights matches beside each thumbnail. Text recognition can miss small or obscured words.",
            ),
            step(
                "Find duplicates",
                "Choose Find duplicates, then Compare. Matching pixels may still belong to different editable projects. Similar results are suggestions.",
            ),
            step(
                "Browse matches",
                "Switch between thumbnails and a compact list. Once the scan finishes, sort by date, name, folder or album. Select a pair to compare both captures side by side.",
            ),
            step(
                "Review",
                "Open a result to inspect it. No files are deleted by the scan. Stop a scan at any time or close the dialog to clear the results.",
            ),
        ],
        tip: None,
        show_shortcut: false,
    },
    Lesson {
        chapter: Customization,
        title: "Manage storage and find your work",
        overview: "Choose where Bediz saves new work and reopen it from the workspace that suits the task.",
        steps: &[
            step(
                "Check the current folder",
                "Open Library → Storage to review totals by type and the largest indexed files. Review a file, reveal it or choose Move to Trash and confirm. Choose Storage folder to change where you save new work.",
            ),
            step(
                "Choose a new storage folder",
                "Select a writable location. Review Move existing captures and projects before confirming. Leave it enabled to move the managed captures and projects, or turn it off to use the new folder for future files.",
            ),
            step(
                "Find a project again",
                "Use Library to browse and search saved work. Use Recents to jump back to something you just opened. Use Albums to manage collections and whether each accepts new captures.",
            ),
        ],
        tip: Some(
            "Recordings are kept in the Recordings subfolder. Keep referenced source videos available when moving or backing up a .bedizvideo project.",
        ),
        show_shortcut: false,
    },
];
