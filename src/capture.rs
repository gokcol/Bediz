//! Native still-image capture for macOS and Windows.
//!
//! macOS uses ScreenCaptureKit's SCScreenshotManager (macOS 14 or later).
//! Windows uses xcap 0.9.8's default GDI BitBlt backend. xcap also supplies
//! non-capturing monitor metadata on both systems.
//! Keep all cropping in the returned image's pixel coordinates: desktop bounds
//! have different units on the two operating systems.

use image::RgbaImage;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureDestination {
    #[default]
    Editor,
    Clipboard,
}
impl CaptureDestination {
    pub const ALL: [Self; 2] = [Self::Editor, Self::Clipboard];
    pub fn label(self) -> &'static str {
        match self {
            Self::Editor => "Editor",
            Self::Clipboard => "Clipboard",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Self::Editor => "Save to Library and open in Editor.",
            Self::Clipboard => {
                "Copy, save to Library, and return to your other app. Your open project stays untouched."
            }
        }
    }
    pub fn capture_label(self) -> &'static str {
        match self {
            Self::Editor => "Capture",
            Self::Clipboard => "Capture & copy",
        }
    }
    pub fn finish_label(self) -> &'static str {
        match self {
            Self::Editor => "Finish & edit",
            Self::Clipboard => "Finish & copy",
        }
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
use xcap::Monitor;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum CaptureMode {
    #[default]
    Region,
    MultiRegion,
    Window,
    FullScreen,
    Scrolling,
    Text,
    Video,
}
impl CaptureMode {
    // Scrolling is a post-selection action. Keep the legacy variant readable
    // for compatibility, but never offer it as a selection mode.
    pub const ALL: [Self; 6] = [
        Self::Region,
        Self::MultiRegion,
        Self::Window,
        Self::FullScreen,
        Self::Text,
        Self::Video,
    ];

    pub fn makes_image(self) -> bool {
        !matches!(self, Self::Text | Self::Video)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Region => "Region",
            Self::MultiRegion => "Multi-region",
            Self::Window => "Window",
            Self::FullScreen => "Full screen",
            Self::Scrolling => "Scrolling",
            Self::Text => "Text",
            Self::Video => "Video",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Self::Region => "Click a window or drag an area. Adjust its edges before capturing.",
            Self::MultiRegion => {
                "Select several areas. Adjust each one, then capture together with transparent gaps."
            }
            Self::Window => "Point to a window, click to select, then capture.",
            Self::FullScreen => "Click the screen to capture, or choose a fixed display.",
            Self::Scrolling => {
                "Click a window or select part of it. Scroll down, then finish. Sections are collected automatically."
            }
            Self::Video => "Record up to four windows together, or a full display.",
            Self::Text => {
                "Select a screen region and copy its text. No image or project is created."
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct WindowInfo {
    pub id: u32,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Enumerated front-to-back. Skip vanished, minimized and own-process windows.
#[cfg(target_os = "macos")]
pub fn windows() -> Result<Vec<WindowInfo>, String> {
    macos::windows()
}

#[cfg(target_os = "windows")]
pub fn windows() -> Result<Vec<WindowInfo>, String> {
    let windows = xcap::Window::all().map_err(|e| format!("Could not list windows: {e}"))?;
    Ok(windows
        .into_iter()
        .filter_map(|w| {
            if w.pid().ok()? == std::process::id() || w.is_minimized().ok()? {
                return None;
            }
            let width = w.width().ok()?;
            let height = w.height().ok()?;
            if width < 40 || height < 40 {
                return None;
            }
            let name = w
                .title()
                .ok()
                .filter(|s| !s.is_empty())
                .or_else(|| w.app_name().ok())?;
            Some(WindowInfo {
                id: w.id().ok()?,
                name,
                x: w.x().ok()?,
                y: w.y().ok()?,
                width,
                height,
            })
        })
        .collect())
}

pub fn capture_window(id: u32, pointer: bool) -> Result<RgbaImage, String> {
    #[cfg(target_os = "macos")]
    {
        macos::capture(id, true, pointer, None)
    }
    #[cfg(target_os = "windows")]
    {
        let window = xcap::Window::all()
            .map_err(capture_error)?
            .into_iter()
            .find(|w| w.id().ok() == Some(id))
            .ok_or("This window is no longer available.")?;
        let mut image = window.capture_image().map_err(capture_error)?;
        if pointer {
            windows_cursor::draw(
                &mut image,
                window.x().map_err(capture_error)?,
                window.y().map_err(capture_error)?,
            )?;
        }
        Ok(image)
    }
}

/// Window scroll samples already have a reference frame and permission.
/// Apply the same short deadline as a region scroll on macOS.
pub(crate) fn capture_scroll_window(id: u32) -> Result<RgbaImage, String> {
    #[cfg(target_os = "macos")]
    return macos::capture_with_region(id, true, false, None, None, true);
    #[cfg(target_os = "windows")]
    capture_window(id, false)
}

pub fn window_thumbnail(id: u32, max_side: u32) -> Result<RgbaImage, String> {
    #[cfg(target_os = "macos")]
    return macos::capture(id, true, false, Some(max_side));
    #[cfg(target_os = "windows")]
    capture_window(id, false).map(|image| image::imageops::thumbnail(&image, max_side, max_side))
}

#[cfg(target_os = "windows")]
#[path = "capture_cursor.rs"]
mod windows_cursor;

/// A currently connected display. IDs are runtime handles; refresh the list
/// after a display is connected/disconnected instead of persisting an ID.
#[derive(Debug, Clone)]
pub struct DisplayInfo {
    pub id: u32,
    pub name: String,
    /// Desktop origin: Quartz points on macOS, physical pixels on Windows.
    /// Origin is the main display's upper-left; x grows right and y grows down.
    /// Displays left of or above the main display can have negative origins.
    pub x: i32,
    pub y: i32,
    /// Desktop extent in the same units as x/y: points on macOS, physical
    /// pixels on Windows. Do not use this as the captured image's pixel size.
    pub width: u32,
    pub height: u32,
    /// Backing-pixel scale on macOS; effective display DPI / 96 on Windows.
    /// The returned capture's actual dimensions remain authoritative.
    pub scale_factor: f32,
    pub is_primary: bool,
}

/// Resolve a selection against freshly enumerated geometry. macOS can replace
/// a mirrored display's runtime ID with its source display; only that explicit
/// relationship is eligible for fallback. Never choose an unrelated display.
pub fn resolve_display(id: u32, displays: &[DisplayInfo]) -> Result<DisplayInfo, String> {
    let ids: Vec<_> = displays.iter().map(|display| display.id).collect();
    let resolved = resolve_display_id(id, &ids, display_mirror_source);
    displays
        .iter()
        .find(|display| Some(display.id) == resolved)
        .cloned()
        .ok_or_else(|| {
            format!(
                "Display {id} is no longer available. Refresh the display list and select a connected display."
            )
        })
}

fn display_mirror_source(id: u32) -> u32 {
    #[cfg(target_os = "macos")]
    {
        objc2_core_graphics::CGDisplayMirrorsDisplay(id)
    }
    #[cfg(not(target_os = "macos"))]
    {
        // Windows monitor handles must match exactly.
        let _ = id;
        0
    }
}

fn resolve_display_id(
    requested: u32,
    available: &[u32],
    mirror_source: impl Fn(u32) -> u32,
) -> Option<u32> {
    if requested == 0 {
        return None;
    }
    if available.contains(&requested) {
        return Some(requested);
    }
    let canonical = |id| match mirror_source(id) {
        0 => id,
        source => source,
    };
    let source = canonical(requested);
    available
        .iter()
        .copied()
        .find(|&id| id != 0 && canonical(id) == source)
}

/// Enumerate displays without capturing pixels or requesting permission.
pub fn displays() -> Result<Vec<DisplayInfo>, String> {
    discover_displays().map(|(displays, _)| displays)
}

pub(crate) fn discover_displays() -> Result<(Vec<DisplayInfo>, usize), String> {
    let monitors = Monitor::all().map_err(|error| {
        format!(
            "Could not list displays. Check that a display is connected, then try again. {error}"
        )
    })?;
    collect_displays(monitors.into_iter().map(|monitor| {
            let id = monitor.id().map_err(|error| error.to_string())?;
            let field_error = |error: xcap::XCapError| {
                format!(
                    "Display {id} changed or could not be read. Refresh the display list and try again. {error}"
                )
            };
            // Avoid xcap::friendly_name here: its macOS implementation invokes
            // NSScreen with an unchecked main-thread marker. Enumeration may
            // legitimately happen on our background capture worker.
            let name = monitor.name().map_err(field_error)?;
            let width = monitor.width().map_err(field_error)?;
            let height = monitor.height().map_err(field_error)?;
            let scale_factor = monitor.scale_factor().map_err(field_error)?;
            if width == 0 || height == 0 || !scale_factor.is_finite() || scale_factor <= 0.0 {
                return Err(format!(
                    "Display {id} has no valid screen geometry. Refresh the display list after the display finishes connecting."
                ));
            }
            Ok(DisplayInfo {
                id,
                name: if name.trim().is_empty() {
                    format!("Display {id}")
                } else {
                    name
                },
                x: monitor.x().map_err(field_error)?,
                y: monitor.y().map_err(field_error)?,
                width,
                height,
                scale_factor,
                is_primary: monitor.is_primary().map_err(field_error)?,

        })
    }))
}

// A display may disconnect between enumeration and reading its geometry.
// Never discard a healthy display because a different device vanished.
fn collect_displays(
    devices: impl Iterator<Item = Result<DisplayInfo, String>>,
) -> Result<(Vec<DisplayInfo>, usize), String> {
    let mut result = Vec::new();
    let mut skipped = 0;
    let mut first_error = None;
    for device in devices {
        match device {
            Ok(display) => result.push(display),
            Err(e) => {
                log::warn!("Skipping display: {e}");
                first_error.get_or_insert(e);
                skipped += 1;
            }
        }
    }
    if result.is_empty() {
        return Err(first_error.unwrap_or_else(|| {
            "No active displays were found. Connect or wake a display and try again.".into()
        }));
    }
    result.sort_by_key(|display| (!display.is_primary, display.x, display.y, display.id));
    Ok((result, skipped))
}

/// Select from freshly enumerated desktop geometry. Mirrored displays that
/// occupy the same desktop rectangle share one overlay.
pub fn capture_targets(
    displays: &[DisplayInfo],
    fixed: Option<u32>,
) -> Result<Vec<DisplayInfo>, String> {
    if let Some(id) = fixed {
        return resolve_display(id, displays).map(|d| vec![d]);
    }
    let mut targets: Vec<DisplayInfo> = Vec::new();
    for display in displays {
        if !targets.iter().any(|d| {
            d.id == display.id
                || (d.x, d.y, d.width, d.height)
                    == (display.x, display.y, display.width, display.height)
        }) {
            targets.push(display.clone());
        }
    }
    if targets.is_empty() {
        Err("No active displays were found. Connect or wake a display and try again.".into())
    } else {
        Ok(targets)
    }
}

/// Capture the selected display at the native capture backend's pixel size.
///
/// Call this on a worker after hiding the editor/selection UI and letting the
/// window compositor update. Only call following an explicit user capture
/// action: ScreenCaptureKit may present its system consent dialog. No files are
/// written and operating-system errors never produce a substitute blank image.
pub fn capture_display(id: u32, pointer: bool) -> Result<RgbaImage, String> {
    #[cfg(target_os = "macos")]
    {
        macos::capture(id, false, pointer, None)
    }
    #[cfg(target_os = "windows")]
    {
        let monitor = selected_monitor(id)?;
        let mut image = monitor.capture_image().map_err(capture_error)?;
        if pointer {
            windows_cursor::draw(
                &mut image,
                monitor.x().map_err(capture_error)?,
                monitor.y().map_err(capture_error)?,
            )?;
        }
        if image.width() == 0 || image.height() == 0 {
            return Err("The operating system returned an empty capture. Wake or unlock the display and try again.".into());
        }
        Ok(image)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = id;
        Err("Screen capture is supported on macOS and Windows.".into())
    }
}

#[cfg(target_os = "windows")]
fn selected_monitor(id: u32) -> Result<Monitor, String> {
    // Check on each sample. Never silently switch displays after a disconnect.
    for monitor in Monitor::all().map_err(capture_error)? {
        if monitor.id().map_err(capture_error)? == id {
            return Ok(monitor);
        }
    }
    Err(format!(
        "Display {id} is no longer available. Refresh the display list and select a connected display."
    ))
}

#[derive(Clone, Copy)]
struct ScrollRegion {
    display_size: (u32, u32),
    rect: crate::selection::PixelRect,
}

impl ScrollRegion {
    fn check(self, size: (u32, u32)) -> Result<(), String> {
        let r = self.rect;
        if size != self.display_size
            || r.width == 0
            || r.height == 0
            || r.x.checked_add(r.width).is_none_or(|x| x > size.0)
            || r.y.checked_add(r.height).is_none_or(|y| y > size.1)
        {
            return Err(
                "The display changed. Finish this capture and select the region again.".into(),
            );
        }
        Ok(())
    }
}

/// Sample just the selected pixels. The selection is relative to the original
/// display image, including on monitors with a negative desktop origin.
pub(crate) fn capture_scroll_region(
    id: u32,
    display_size: (u32, u32),
    rect: crate::selection::PixelRect,
) -> Result<RgbaImage, String> {
    let region = ScrollRegion { display_size, rect };
    #[cfg(target_os = "windows")]
    let image = {
        let monitor = selected_monitor(id)?;
        region.check((
            monitor.width().map_err(capture_error)?,
            monitor.height().map_err(capture_error)?,
        ))?;
        monitor
            .capture_region(rect.x, rect.y, rect.width, rect.height)
            .map_err(capture_error)?
    };
    #[cfg(target_os = "macos")]
    let image = macos::capture_with_region(id, false, false, None, Some(region), true)?;
    if image.dimensions() != (rect.width, rect.height) {
        return Err(
            "The captured region changed size. Finish this capture and select it again.".into(),
        );
    }
    Ok(image)
}

#[cfg(target_os = "windows")]
fn capture_error(error: xcap::XCapError) -> String {
    format!(
        "Windows could not capture the display. Wake or unlock it, close any secure desktop prompt, refresh the display list, and try again. Details: {error}"
    )
}

/// Query permission without showing a permission prompt.
///
/// This is a UI hint, not a replacement for ScreenCaptureKit's error result.
/// In particular, stale code-signing grants can disagree with the Settings UI.
/// A user-triggered capture must let ScreenCaptureKit enforce authorization.
///
/// Windows does not have an equivalent permission gate for this GDI capture
/// path; true does not guarantee capture of protected or secure content.
pub fn screen_capture_permission() -> bool {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: This system function takes no pointers and only queries the
        // process's Screen Recording permission. It is available since 10.15.
        unsafe { CGPreflightScreenCaptureAccess() }
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

/// Ask macOS for Screen Recording permission following an explicit user action.
/// Call from the app's UI thread; opening the app or listing displays must not
/// call this function. A grant may require restarting the app before capture.
pub fn request_screen_capture_permission() -> bool {
    #[cfg(target_os = "macos")]
    {
        if screen_capture_permission() {
            return true;
        }
        // SAFETY: This system function takes no pointers and displays the
        // system-managed consent flow for the calling process.
        unsafe { CGRequestScreenCaptureAccess() }
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

#[cfg(target_os = "macos")]
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
}

#[cfg(target_os = "macos")]
mod macos {
    use std::{
        sync::mpsc,
        time::{Duration, Instant},
    };

    use block2::RcBlock;
    use image::RgbaImage;
    use objc2::{AnyThread, rc::autoreleasepool};
    use objc2_core_foundation::{
        CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect,
    };
    use objc2_core_graphics::{
        CGDataProvider, CGImage, CGImageAlphaInfo, CGRectMakeWithDictionaryRepresentation,
        CGWindowListCopyWindowInfo, CGWindowListOption, kCGColorSpaceSRGB, kCGNormalWindowLevel,
        kCGUtilityWindowLevel, kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer, kCGWindowName,
        kCGWindowNumber, kCGWindowOwnerName, kCGWindowOwnerPID, kCGWindowSharingState,
    };
    use objc2_foundation::{NSArray, NSError};
    use objc2_screen_capture_kit::{
        SCContentFilter, SCScreenshotManager, SCShareableContent, SCStreamConfiguration, SCWindow,
    };

    type CaptureResult = Result<RgbaImage, String>;

    fn is_app_window_layer(layer: i32) -> bool {
        // The menu bar, camera notch and other system overlays sit above
        // utility windows. Their bounds can cover the entire desktop.
        (kCGNormalWindowLevel..=kCGUtilityWindowLevel).contains(&layer)
    }

    pub(super) fn windows() -> Result<Vec<super::WindowInfo>, String> {
        let list = CGWindowListCopyWindowInfo(
            CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
            0,
        )
        .ok_or("Could not list on-screen windows.")?;
        // SAFETY: Core Graphics returns a list of retained CF window dictionaries.
        let list: CFRetained<CFArray<CFType>> = unsafe { CFRetained::cast_unchecked(list) };
        let own_pid = std::process::id() as i32;
        Ok(list
            .iter()
            .filter_map(|entry| window_info(entry, own_pid))
            .collect())
    }

    fn window_info(entry: CFRetained<CFType>, own_pid: i32) -> Option<super::WindowInfo> {
        let entry = entry.downcast::<CFDictionary>().ok()?;
        // SAFETY: Core Graphics window dictionaries have CFString keys and
        // CFType values. The exported keys are immutable framework strings.
        unsafe {
            let entry: CFRetained<CFDictionary<CFString, CFType>> =
                CFRetained::cast_unchecked(entry);
            let number = |key: &CFString| entry.get(key)?.downcast::<CFNumber>().ok();
            let name = |key: &CFString| {
                let name = entry.get(key)?.downcast::<CFString>().ok()?.to_string();
                (!name.is_empty()).then_some(name)
            };
            if number(kCGWindowOwnerPID)?.as_i32()? == own_pid
                || !is_app_window_layer(number(kCGWindowLayer)?.as_i32()?)
                || number(kCGWindowSharingState)?.as_i32()? == 0
                || number(kCGWindowAlpha)?.as_f64()? <= 0.
            {
                return None;
            }
            let bounds = entry
                .get(kCGWindowBounds)?
                .downcast::<CFDictionary>()
                .ok()?;
            let mut rect = CGRect::default();
            if !CGRectMakeWithDictionaryRepresentation(Some(&bounds), &mut rect)
                || rect.size.width < 40.
                || rect.size.height < 40.
            {
                return None;
            }
            Some(super::WindowInfo {
                id: u32::try_from(number(kCGWindowNumber)?.as_i64()?).ok()?,
                name: name(kCGWindowName).or_else(|| name(kCGWindowOwnerName))?,
                x: rect.origin.x as i32,
                y: rect.origin.y as i32,
                width: rect.size.width as u32,
                height: rect.size.height as u32,
            })
        }
    }

    pub(super) fn capture(
        target_id: u32,
        window: bool,
        pointer: bool,
        max_side: Option<u32>,
    ) -> CaptureResult {
        capture_with_region(target_id, window, pointer, max_side, None, false)
    }

    pub(super) fn capture_with_region(
        target_id: u32,
        window: bool,
        pointer: bool,
        max_side: Option<u32>,
        region: Option<super::ScrollRegion>,
        scroll_sample: bool,
    ) -> CaptureResult {
        if !objc2::available!(macos = 14.0) {
            return Err("Native screenshots require macOS 14 or later.".into());
        }
        // A synchronous wait is safe on the app's worker, never on the UI
        // thread: system consent and ScreenCaptureKit callbacks need it alive.
        if objc2::MainThreadMarker::new().is_some() {
            return Err("Screen capture must run on a background worker.".into());
        }

        let (sender, receiver) = mpsc::channel::<CaptureResult>();
        // A scroll already has permission and a reference frame. Do not
        // leave the controller waiting a full permission-dialog timeout.
        let deadline = Instant::now() + Duration::from_secs(if scroll_sample { 4 } else { 60 });
        autoreleasepool(|_| {
            let completion = RcBlock::new(
                move |content: *mut SCShareableContent, error: *mut NSError| {
                    // Permission UI can outlive our wait. A late grant must
                    // not start a screenshot for a request already expired.
                    if Instant::now() >= deadline {
                        return;
                    }
                    autoreleasepool(|_| {
                        // SAFETY: ScreenCaptureKit supplies valid borrowed
                        // objects for this callback's lifetime, or null.
                        let result = unsafe {
                            if let Some(error) = error.as_ref() {
                                Err(describe_error("enumerate shareable displays", error))
                            } else if let Some(content) = content.as_ref() {
                                start_screenshot(
                                    content,
                                    target_id,
                                    window,
                                    pointer,
                                    (max_side, region),
                                    sender.clone(),
                                    deadline,
                                )
                            } else {
                                Err("ScreenCaptureKit returned no shareable display content."
                                    .into())
                            }
                        };
                        if let Err(error) = result {
                            let _ = sender.send(Err(error));
                        }
                    });
                },
            );
            // SAFETY: This is invoked only on an explicit capture action.
            // ScreenCaptureKit owns a copy of the completion until it finishes.
            // Unlike legacy CG image calls, permission denial is an NSError.
            unsafe {
                SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
                    false, true, &completion,
                );
            }
        });
        receiver.recv_timeout(deadline.saturating_duration_since(Instant::now())).map_err(|error| {
            if scroll_sample {
                "The scroll target did not respond. Check the window and try again.".to_owned()
            } else {
                format!("ScreenCaptureKit did not finish the capture: {error}. Complete any macOS permission dialog, then try Capture again.")
            }
        })?
    }

    /// Create the request while the shareable-content callback owns its objects.
    /// No Objective-C objects are passed through the Rust channel.
    unsafe fn start_screenshot(
        content: &SCShareableContent,
        target_id: u32,
        window: bool,
        pointer: bool,
        (max_side, region): (Option<u32>, Option<super::ScrollRegion>),
        sender: mpsc::Sender<CaptureResult>,
        deadline: Instant,
    ) -> Result<(), String> {
        // SAFETY: These framework methods and pointPixelScale/contentRect are
        // available on the macOS 14+ path checked before entering the callback.
        unsafe {
            let filter = if window {
                let window = content
                    .windows()
                    .iter()
                    .find(|w| {
                        w.windowID() == target_id
                            && i32::try_from(w.windowLayer()).is_ok_and(is_app_window_layer)
                    })
                    .ok_or("The selected window is no longer available.")?;
                SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), &window)
            } else {
                let displays = content.displays();
                let ids: Vec<_> = displays.iter().map(|display| display.displayID()).collect();
                // CoreGraphics and ScreenCaptureKit may expose different
                // members of one mirrored desktop. Resolve only that verified
                // mirror family, never an arbitrary remaining display.
                let display_id =
                    super::resolve_display_id(target_id, &ids, super::display_mirror_source)
                        .ok_or("The selected display is no longer available.")?;
                let display = displays
                    .iter()
                    .find(|d| d.displayID() == display_id)
                    .ok_or("The selected display is no longer available.")?;
                // Exclude our process explicitly, rather than waiting for the
                // compositor to remove the just-hidden editor. This initializer
                // retains the desktop, menu bar and Dock in the captured image.
                let own_apps: Vec<_> = content
                    .applications()
                    .iter()
                    .filter(|app| app.processID() == std::process::id() as i32)
                    .collect();
                SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(
                    SCContentFilter::alloc(),
                    &display,
                    &NSArray::from_retained_slice(&own_apps),
                    &NSArray::<SCWindow>::new(),
                )
            };
            let scale = f64::from(filter.pointPixelScale());
            let rect = filter.contentRect();
            let width = (rect.size.width * scale).round();
            let height = (rect.size.height * scale).round();
            if !width.is_finite()
                || !height.is_finite()
                || width < 1.0
                || height < 1.0
                || width > f64::from(u32::MAX)
                || height > f64::from(u32::MAX)
            {
                return Err("ScreenCaptureKit returned invalid display dimensions.".into());
            }
            let configuration = SCStreamConfiguration::new();
            let (width, height) = if let Some(region) = region {
                region.check((width as u32, height as u32))?;
                configuration.setSourceRect(source_rect(region.rect, scale));
                (f64::from(region.rect.width), f64::from(region.rect.height))
            } else {
                (width, height)
            };
            let factor = max_side.map_or(1., |max_side| {
                (f64::from(max_side) / width.max(height)).min(1.)
            });
            configuration.setWidth((width * factor).round().max(1.) as usize);
            configuration.setHeight((height * factor).round().max(1.) as usize);
            configuration.setShowsCursor(pointer);
            configuration.setIgnoreShadowsSingleWindow(true);
            configuration.setScalesToFit(max_side.is_some());
            configuration.setPixelFormat(u32::from_be_bytes(*b"BGRA"));
            configuration.setColorSpaceName(kCGColorSpaceSRGB);

            // Preserve request objects explicitly through asynchronous capture.
            let retained_filter = filter.clone();
            let retained_configuration = configuration.clone();
            let completion = RcBlock::new(move |image: *mut CGImage, error: *mut NSError| {
                let _keep_alive = (&retained_filter, &retained_configuration);
                if Instant::now() >= deadline {
                    return;
                }
                autoreleasepool(|_| {
                    let result = if let Some(error) = error.as_ref() {
                        Err(describe_error("capture the display", error))
                    } else if let Some(image) = image.as_ref() {
                        copy_image(image)
                    } else {
                        Err("ScreenCaptureKit returned no screenshot.".into())
                    };
                    let _ = sender.send(result);
                });
            });
            if Instant::now() >= deadline {
                return Err("The screenshot request expired. Try Capture again.".into());
            }
            SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
                &filter,
                &configuration,
                Some(&completion),
            );
        }
        Ok(())
    }

    fn source_rect(rect: crate::selection::PixelRect, scale: f64) -> CGRect {
        use objc2_core_foundation::{CGPoint, CGSize};
        CGRect::new(
            CGPoint::new(f64::from(rect.x) / scale, f64::from(rect.y) / scale),
            CGSize::new(
                f64::from(rect.width) / scale,
                f64::from(rect.height) / scale,
            ),
        )
    }

    fn describe_error(action: &str, error: &NSError) -> String {
        use objc2_screen_capture_kit::{SCStreamErrorCode, SCStreamErrorDomain};
        // A locked Mac can report an internal stream failure even with full
        // screen recording access. Avoid telling the user to quit mid-scroll.
        // SAFETY: ScreenCaptureKit exports an immutable error-domain string.
        if &*error.domain() == unsafe { SCStreamErrorDomain }
            && matches!(
                SCStreamErrorCode(error.code()),
                SCStreamErrorCode::InternalError | SCStreamErrorCode::FailedToStart
            )
        {
            return format!(
                "macOS couldn't {action}. Check that your Mac is unlocked and the display is awake, then try again. (Error {})",
                error.code()
            );
        }
        format!(
            "ScreenCaptureKit could not {action}: {} ({} {}). Check Bediz's Screen & System Audio Recording permission, then quit and reopen this exact app bundle. If access is already enabled, macOS may be retaining a grant for an older signing identity.",
            error.localizedDescription(),
            error.domain(),
            error.code(),
        )
    }

    fn copy_image(image: &CGImage) -> CaptureResult {
        let width = CGImage::width(Some(image));
        let height = CGImage::height(Some(image));
        let stride = CGImage::bytes_per_row(Some(image));
        if width == 0 || height == 0 || width > u32::MAX as usize || height > u32::MAX as usize {
            return Err("ScreenCaptureKit returned an empty or oversized screenshot.".into());
        }
        if CGImage::bits_per_component(Some(image)) != 8
            || CGImage::bits_per_pixel(Some(image)) != 32
        {
            return Err(
                "ScreenCaptureKit did not return the requested 8-bit BGRA screenshot.".into(),
            );
        }
        let alpha = CGImage::alpha_info(Some(image));
        if alpha != CGImageAlphaInfo::PremultipliedFirst
            && alpha != CGImageAlphaInfo::First
            && alpha != CGImageAlphaInfo::NoneSkipFirst
        {
            return Err(format!(
                "ScreenCaptureKit returned an unexpected alpha layout ({alpha:?})."
            ));
        }
        let provider = CGImage::data_provider(Some(image))
            .ok_or("ScreenCaptureKit screenshot has no pixel provider.")?;
        let data = CGDataProvider::data(Some(&provider))
            .ok_or("Could not read ScreenCaptureKit screenshot pixels.")?;
        // SAFETY: CGDataProviderCopyData returns an immutable, retained snapshot.
        // We hold it for this synchronous conversion and never mutate or share it.
        // Only the converted RGBA pixels leave this function.
        copy_bgra(
            unsafe { data.as_bytes_unchecked() },
            width as u32,
            height as u32,
            stride,
            alpha == CGImageAlphaInfo::PremultipliedFirst,
            alpha == CGImageAlphaInfo::NoneSkipFirst,
        )
    }

    // SCScreenshotManager documents BGRA for SDR screenshots. Respect its row
    // stride and convert premultiplied alpha to image::RgbaImage's straight alpha.
    fn copy_bgra(
        data: &[u8],
        width: u32,
        height: u32,
        stride: usize,
        premultiplied: bool,
        opaque: bool,
    ) -> CaptureResult {
        let row_bytes = (width as usize)
            .checked_mul(4)
            .ok_or("Screenshot row is too large.")?;
        let required = stride
            .checked_mul(height as usize)
            .ok_or("Screenshot buffer is too large.")?;
        let output_size = row_bytes
            .checked_mul(height as usize)
            .ok_or("Screenshot buffer is too large.")?;
        if width == 0 || height == 0 || stride < row_bytes || data.len() < required {
            return Err("ScreenCaptureKit returned an incomplete pixel buffer.".into());
        }
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(output_size)
            .map_err(|error| format!("Cannot allocate screenshot: {error}"))?;
        for row in data.chunks_exact(stride).take(height as usize) {
            let row = &row[..row_bytes];
            // Avoid per-pixel alpha tests and division on solid display rows.
            // Copy only the active bytes; ScreenCaptureKit can pad the stride.
            if opaque || !premultiplied || row.as_chunks::<4>().0.iter().all(|p| p[3] == 255) {
                let start = rgba.len();
                rgba.extend_from_slice(row);
                for pixel in rgba[start..].as_chunks_mut::<4>().0 {
                    pixel.swap(0, 2);
                    if opaque {
                        pixel[3] = 255;
                    }
                }
                continue;
            }
            for bgra in row.as_chunks::<4>().0 {
                let alpha = bgra[3];
                let straight = |component: u8| -> u8 {
                    if alpha > 0 && alpha < 255 {
                        ((u32::from(component) * 255 + u32::from(alpha) / 2) / u32::from(alpha))
                            .min(255) as u8
                    } else {
                        component
                    }
                };
                rgba.extend_from_slice(&[
                    straight(bgra[2]),
                    straight(bgra[1]),
                    straight(bgra[0]),
                    alpha,
                ]);
            }
        }
        RgbaImage::from_raw(width, height, rgba)
            .ok_or("Could not construct the screenshot image.".into())
    }

    #[cfg(test)]
    mod tests {
        use super::{copy_bgra, is_app_window_layer};
        use objc2_core_graphics::{
            kCGDesktopWindowLevel, kCGDockWindowLevel, kCGFloatingWindowLevel,
            kCGModalPanelWindowLevel, kCGNormalWindowLevel, kCGUtilityWindowLevel,
        };

        #[test]
        fn scroll_source_rect_preserves_odd_retina_pixel_edges() {
            let rect = crate::selection::PixelRect {
                x: 13,
                y: 25,
                width: 1355,
                height: 723,
            };
            let source = super::source_rect(rect, 2.);
            assert_eq!((source.origin.x, source.origin.y), (6.5, 12.5));
            assert_eq!((source.size.width, source.size.height), (677.5, 361.5));
        }

        #[test]
        fn window_picker_accepts_app_windows_below_system_overlays() {
            for layer in [
                kCGNormalWindowLevel,
                kCGFloatingWindowLevel,
                kCGModalPanelWindowLevel,
                kCGUtilityWindowLevel,
            ] {
                assert!(is_app_window_layer(layer));
            }
            for layer in [kCGDesktopWindowLevel, kCGDockWindowLevel, 25, 26] {
                assert!(!is_app_window_layer(layer));
            }
        }

        #[test]
        fn fast_rows_match_straight_alpha_for_every_channel_and_alpha_mode() {
            let stride = 256 * 4 + 12;
            let mut input = vec![42u8; stride * 2];
            for y in 0..2 {
                for n in 0..256 {
                    let i = y * stride + 4 * n;
                    input[i..i + 4].copy_from_slice(&[
                        n as u8,
                        57,
                        89,
                        if y == 0 { 255 } else { n as u8 },
                    ]);
                }
            }
            for opaque in [false, true] {
                for premul in [false, true] {
                    let output = copy_bgra(&input, 256, 2, stride, premul, opaque).unwrap();
                    for (x, y, p) in output.enumerate_pixels() {
                        let a = if opaque || y == 0 { 255 } else { x };
                        let channel = |v: u32| {
                            if premul && a > 0 {
                                ((v * 255 + a / 2) / a).min(255) as u8
                            } else {
                                v as u8
                            }
                        };
                        assert_eq!(p.0, [channel(89), channel(57), channel(x), a as u8]);
                    }
                }
            }
        }

        #[test]
        fn bgra_conversion_respects_padding_orientation_and_premultiplied_alpha() {
            let bytes = [
                10, 20, 30, 255, 99, 99, 99, 99, 10, 20, 30, 128, 88, 88, 88, 88,
            ];
            let image = copy_bgra(&bytes, 1, 2, 8, true, false).unwrap();
            assert_eq!(image.get_pixel(0, 0).0, [30, 20, 10, 255]);
            assert_eq!(image.get_pixel(0, 1).0, [60, 40, 20, 128]);
            assert!(copy_bgra(&bytes[..8], 1, 2, 8, false, false).is_err());
            assert!(copy_bgra(&bytes, 2, 1, 4, false, false).is_err());
        }
    }
}

#[cfg(test)]
mod display_tests {
    use super::{DisplayInfo, resolve_display, resolve_display_id};

    #[test]
    fn scroll_region_refuses_resized_displays_and_invalid_edges() {
        let region = super::ScrollRegion {
            display_size: (1920, 1080),
            rect: crate::selection::PixelRect {
                x: 120,
                y: 80,
                width: 1800,
                height: 1000,
            },
        };
        assert!(region.check((1920, 1080)).is_ok());
        assert!(region.check((2560, 1440)).is_err());
        for x in [121, u32::MAX] {
            let mut invalid = region;
            invalid.rect.x = x;
            assert!(invalid.check((1920, 1080)).is_err());
        }
    }

    fn mirror_source(id: u32) -> u32 {
        match id {
            11 | 12 => 22,
            33 => 44,
            _ => 0,
        }
    }

    #[test]
    fn any_display_includes_extended_desktop_and_deduplicates_mirrors() {
        let display = DisplayInfo {
            id: 1,
            name: "Main".into(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.,
            is_primary: true,
        };
        let mut left = display.clone();
        left.id = 2;
        left.x = -2560;
        left.y = -200;
        left.width = 2560;
        left.scale_factor = 1.5;
        left.is_primary = false;
        let mut mirror = display.clone();
        mirror.id = 3;
        let (displays, skipped) = super::collect_displays(
            [Ok(left), Err("Unplugged".into()), Ok(display), Ok(mirror)].into_iter(),
        )
        .unwrap();
        assert_eq!(skipped, 1);
        assert_eq!(
            super::collect_displays([Err("Unplugged".into())].into_iter()).unwrap_err(),
            "Unplugged"
        );
        let targets = super::capture_targets(&displays, None).unwrap();
        assert_eq!(targets.iter().map(|d| d.id).collect::<Vec<_>>(), vec![1, 2]);
        assert_eq!(
            (
                targets[1].x,
                targets[1].y,
                targets[1].width,
                targets[1].scale_factor
            ),
            (-2560, -200, 2560, 1.5)
        );
        assert_eq!(super::capture_targets(&displays, Some(2)).unwrap()[0].id, 2);
        // Zero is always invalid. Other synthetic IDs must not be sent to the
        // host's mirror service: headless Macs can alias unknown IDs together.
        // Missing/unrelated IDs are covered with a fake mirror service below.
        assert!(super::capture_targets(&displays, Some(0)).is_err());
        assert!(super::capture_targets(&[], None).is_err());
    }

    #[test]
    fn exact_display_wins_over_other_mirror_members() {
        assert_eq!(
            resolve_display_id(11, &[22, 12, 11], mirror_source),
            Some(11)
        );
    }

    #[test]
    fn mirrored_selection_resolves_only_within_its_family() {
        assert_eq!(resolve_display_id(11, &[33, 22], mirror_source), Some(22));
        assert_eq!(resolve_display_id(22, &[33, 11], mirror_source), Some(11));
        assert_eq!(resolve_display_id(11, &[12], mirror_source), Some(12));
    }

    #[test]
    fn unrelated_or_missing_displays_do_not_fall_back() {
        assert_eq!(resolve_display_id(11, &[33], mirror_source), None);
        assert_eq!(resolve_display_id(55, &[22, 44], mirror_source), None);
        assert_eq!(resolve_display_id(11, &[], mirror_source), None);
        assert_eq!(resolve_display_id(11, &[22], |_| 0), None);
    }

    #[test]
    fn zero_is_never_a_display_or_mirror_match() {
        assert_eq!(resolve_display_id(0, &[0, 22], mirror_source), None);
        assert_eq!(resolve_display_id(11, &[0], |_| 22), None);
    }

    #[test]
    fn refreshed_display_geometry_is_returned_in_full() {
        let display = DisplayInfo {
            id: 22,
            name: "Fresh display".into(),
            x: -1920,
            y: 100,
            width: 1920,
            height: 1080,
            scale_factor: 2.0,
            is_primary: false,
        };
        let resolved = resolve_display(22, &[display]).unwrap();
        assert_eq!(resolved.name, "Fresh display");
        assert_eq!((resolved.x, resolved.y), (-1920, 100));
        assert_eq!((resolved.width, resolved.height), (1920, 1080));
        assert_eq!(resolved.scale_factor, 2.0);
        assert!(!resolved.is_primary);
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires a connected mirrored display and native display-service access"]
    fn native_mirror_members_resolve_to_the_current_desktop_without_capturing_pixels() {
        use objc2_core_graphics::{CGDisplayMirrorsDisplay, CGError, CGGetOnlineDisplayList};

        let displays = super::displays().unwrap();
        let mut ids = [0; 32];
        let mut count = 0;
        // SAFETY: The output buffers remain valid for the synchronous query.
        let error =
            unsafe { CGGetOnlineDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) };
        assert_eq!(error, CGError::Success);
        let mut mirrors = 0;
        for &id in &ids[..count as usize] {
            let source = CGDisplayMirrorsDisplay(id);
            if source == 0 {
                continue;
            }
            let resolved = resolve_display(id, &displays).unwrap();
            assert!(resolved.id == id || resolved.id == source);
            assert!(resolved.width > 0 && resolved.height > 0);
            println!(
                "Mirror {id} -> desktop {} at {}, {} ({} x {})",
                resolved.id, resolved.x, resolved.y, resolved.width, resolved.height
            );
            mirrors += 1;
        }
        assert!(mirrors > 0, "this diagnostic requires an active mirror set");
    }
}
