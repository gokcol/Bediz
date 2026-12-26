//! Scroll signals and explicit steps for the selected window.
use crate::scroll_capture::{PanSample, ScrollDirection};
use block2::RcBlock;
use eframe::egui::{Pos2, Rect};
use objc2::{MainThreadMarker, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{NSEvent, NSEventMask, NSEventType, NSRunningApplication, NSWorkspace};
use objc2_core_foundation::{
    CFArray, CFDictionary, CFGetTypeID, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect,
};
use objc2_core_graphics::{
    CGDisplayBounds, CGError, CGEvent, CGEventFlags, CGEventTapLocation, CGGetDisplaysWithPoint,
    CGPreflightPostEventAccess, CGRectContainsPoint, CGRectContainsRect,
    CGRectMakeWithDictionaryRepresentation, CGScrollEventUnit, CGWarpMouseCursorPosition,
    CGWindowListCopyWindowInfo, CGWindowListOption,
};
use std::{
    cell::Cell,
    collections::VecDeque,
    ptr::NonNull,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

pub(crate) struct Signals {
    monitor: Option<Retained<AnyObject>>,
    gesture: Arc<AtomicI64>,
    scrollbars: Arc<ScrollPositions>,
    commands: Option<mpsc::Sender<Step>>,
}

struct ScrollPositions {
    offsets: [AtomicU64; 2],
    bottom_on_retry: AtomicBool,
}

struct Step {
    direction: ScrollDirection,
    points: i32,
    wheel_retry: bool,
    stop: Arc<AtomicBool>,
    result: mpsc::Sender<Result<bool, String>>,
}

impl Signals {
    pub(crate) fn can_step(&self) -> bool {
        self.commands.is_some()
    }

    pub(crate) fn start(
        window: Option<u32>,
        bounds: Rect,
        horizontal: bool,
        whole_window: bool,
    ) -> Option<Self> {
        MainThreadMarker::new()?;
        let gesture = Arc::new(AtomicI64::new(0));
        let position = gesture.clone();
        let dragging = Cell::new(false);
        let on_input = RcBlock::new(move |event: NonNull<NSEvent>| {
            // SAFETY: AppKit keeps this event alive throughout the callback.
            let event = unsafe { event.as_ref() };
            let inside = || super::desktop_pointer().is_some_and(|p| bounds.contains(p));
            let (x, y) = match event.r#type() {
                NSEventType::LeftMouseDown => {
                    dragging.set(inside());
                    return;
                }
                NSEventType::LeftMouseUp => {
                    dragging.set(false);
                    return;
                }
                NSEventType::LeftMouseDragged if dragging.get() && inside() => {
                    (event.deltaX(), event.deltaY())
                }
                NSEventType::ScrollWheel if inside() => {
                    (event.scrollingDeltaX(), event.scrollingDeltaY())
                }
                _ => return,
            };
            if x.is_finite() && x.abs() > y.abs() {
                // AppKit reports the movement of the content; the viewport
                // moves the other way. This sign is only an alignment hint.
                position.fetch_add((-16. * x).round() as i64, Ordering::Relaxed);
            }
        });
        let monitor = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(
            NSEventMask::ScrollWheel
                | NSEventMask::LeftMouseDown
                | NSEventMask::LeftMouseUp
                | NSEventMask::LeftMouseDragged,
            &on_input,
        );
        let scrollbars = Arc::new(ScrollPositions {
            offsets: std::array::from_fn(|_| AtomicU64::new(f64::NAN.to_bits())),
            bottom_on_retry: AtomicBool::new(false),
        });
        // The Store edition stitches user-controlled scrolls. Never request
        // Accessibility permission or send synthetic input to another app.
        let commands = if cfg!(mac_app_store) {
            None
        } else {
            window.and_then(|id| {
                let point = if whole_window {
                    exposed_scroll_point(id, bounds).unwrap_or_else(|| bounds.center())
                } else {
                    bounds.center()
                };
                let (_, pid) = window_at(point, Some(id), false)?;
                let (tx, rx) = mpsc::channel();
                let samples = scrollbars.clone();
                std::thread::Builder::new()
                    .name("panorama-scrollbars".into())
                    .spawn(move || watch_scrollbars(id, pid, point, horizontal, samples, rx))
                    .ok()?;
                Some(tx)
            })
        };
        Some(Self {
            monitor,
            gesture,
            scrollbars,
            commands,
        })
    }

    pub(crate) fn stepper(
        &self,
    ) -> impl Fn(ScrollDirection, i32, bool, Arc<AtomicBool>) -> Result<bool, String> + Send + 'static
    {
        let commands = self.commands.clone();
        move |direction, points, wheel_retry, stop| {
            let Some(commands) = &commands else {
                return Err(
                    "Center the selection over a visible document, or choose Manual.".into(),
                );
            };
            let (result, reply) = mpsc::channel();
            commands
                .send(Step {
                    direction,
                    points,
                    wheel_retry,
                    stop: stop.clone(),
                    result,
                })
                .map_err(|_| {
                    "The scrolling window is unavailable. Choose Manual or Done.".to_owned()
                })?;
            match reply.recv_timeout(Duration::from_secs(2)) {
                Ok(result) => result,
                Err(_) => {
                    stop.store(true, Ordering::Release);
                    Err("The window did not respond. Choose Manual or Done.".into())
                }
            }
        }
    }

    pub(crate) fn sampler(&self) -> impl Fn() -> PanSample + Send + 'static {
        let gesture = self.gesture.clone();
        let scrollbars = self.scrollbars.clone();
        move || {
            let position = |axis: usize| {
                let value = f64::from_bits(scrollbars.offsets[axis].load(Ordering::Relaxed));
                value.is_finite().then_some(value)
            };
            PanSample {
                scrollbar: position(0),
                vertical_scrollbar: position(1),
                bottom_on_retry: scrollbars.bottom_on_retry.load(Ordering::Relaxed),
                gesture: gesture.load(Ordering::Relaxed),
            }
        }
    }
}

fn exposed_scroll_point(window: u32, bounds: Rect) -> Option<Pos2> {
    if !bounds.is_positive() {
        return None;
    }
    // Keep one point for the session so input does not jump between panes.
    // Try the middle first, then the exposed areas to either side of it.
    [
        [0.50, 0.50],
        [0.32, 0.50],
        [0.68, 0.50],
        [0.15, 0.50],
        [0.85, 0.50],
        [0.50, 0.32],
        [0.50, 0.68],
        [0.32, 0.32],
        [0.68, 0.32],
        [0.32, 0.68],
        [0.68, 0.68],
    ]
    .into_iter()
    .map(|[x, y]| bounds.min + eframe::egui::vec2(x, y) * bounds.size())
    .find(|&point| window_at(point, None, true).is_some_and(|(id, _)| id == window))
}

impl Drop for Signals {
    fn drop(&mut self) {
        if let Some(monitor) = &self.monitor {
            // SAFETY: The token was returned by AppKit; the UI drops the
            // session on the main thread, and removes it exactly once.
            unsafe { NSEvent::removeMonitor(monitor) };
        }
    }
}

type Scrollbar = (CFRetained<CFType>, f64);

fn watch_scrollbars(
    window: u32,
    pid: i32,
    point: Pos2,
    horizontal: bool,
    samples: Arc<ScrollPositions>,
    commands: mpsc::Receiver<Step>,
) {
    // Reading accessibility elements and posting a wheel event are separate
    // permissions. A denied or missing AX tree must not disable wheel input.
    // SAFETY: The trust query does not prompt or change access.
    let mut trusted = unsafe { AXIsProcessTrusted() };
    let mut bars = if trusted {
        find_scrollbars(pid, point, horizontal).unwrap_or_default()
    } else {
        [None, None]
    };
    let value = CFString::from_str("AXValue");
    let mut route_under_pointer = false;
    loop {
        for (bar, sample) in bars.iter().zip(samples.offsets.iter()) {
            let position = bar.as_ref().map_or(f64::NAN, |(bar, origin)| {
                number(bar, &value).map_or(f64::NAN, |current| current - origin)
            });
            sample.store(position.to_bits(), Ordering::Relaxed);
        }
        match commands.recv_timeout(Duration::from_millis(90)) {
            Ok(step) => {
                // The user can grant or revoke access while capture is paused.
                // SAFETY: This only checks the current process's AX access.
                let access = unsafe { AXIsProcessTrusted() };
                if access != trusted {
                    trusted = access;
                    bars = if trusted {
                        find_scrollbars(pid, point, horizontal).unwrap_or_default()
                    } else {
                        [None, None]
                    };
                }
                let axis = usize::from(!step.direction.horizontal());
                // Only consult the limit after a failed downward step. A
                // stationary screenshot alone can also mean a delayed app.
                let bottom = step.wheel_retry
                    && step.direction == ScrollDirection::Down
                    && bars[1].as_ref().is_some_and(|(bar, origin)| {
                        let max = CFString::from_str("AXMaxValue");
                        number(bar, &value)
                            .zip(number(bar, &max))
                            .is_some_and(|(now, end)| end > *origin && (now - end).abs() <= 1e-8)
                    });
                samples.bottom_on_retry.store(bottom, Ordering::Relaxed);
                let route = step.wheel_retry || route_under_pointer;
                let result = move_step(
                    window,
                    pid,
                    point,
                    bars[axis].as_ref(),
                    &value,
                    &step,
                    route,
                );
                if matches!(result, Ok(true)) && route {
                    route_under_pointer = true;
                }
                let _ = step.result.send(result);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn screen_at(point: CGPoint) -> Option<CGRect> {
    let mut display = 0;
    let mut count = 0;
    // SAFETY: Both outputs are writable for the requested single display.
    let result = unsafe { CGGetDisplaysWithPoint(point, 1, &mut display, &mut count) };
    (result == CGError::Success && count == 1).then(|| CGDisplayBounds(display))
}

// In full-screen Spaces the Dock and menu bar can both publish transparent
// surfaces covering a display. The Dock also has real, smaller windows.
// Keep real menus, other overlays and Bediz's own scroll controls as blockers.
fn is_system_backdrop(
    owner: Option<&CFString>,
    title: Option<&CFString>,
    level: Option<i32>,
    bounds: CGRect,
    screen: impl FnOnce() -> Option<CGRect>,
) -> bool {
    level.is_some_and(|level| level > objc2_core_graphics::kCGUtilityWindowLevel)
        && owner.is_some_and(|name| {
            name == &*CFString::from_str("MenuBarAgent")
                || (level == Some(objc2_core_graphics::kCGDockWindowLevel)
                    && name == &*CFString::from_str("Dock")
                    && title == Some(name))
        })
        && screen().is_some_and(|display| CGRectContainsRect(bounds, display))
}

#[test]
fn auto_scroll_does_not_look_through_a_menu_or_another_app() {
    use objc2_core_foundation::CGSize;
    let desktop = CGRect::new(CGPoint::new(-1512., 0.), CGSize::new(1512., 993.));
    let menu = CGRect::new(desktop.origin, CGSize::new(300., 420.));
    let agent = CFString::from_str("MenuBarAgent");
    let other = CFString::from_str("Other");
    let check = |owner: &CFString, level, bounds| {
        is_system_backdrop(Some(owner), Some(owner), Some(level), bounds, || {
            Some(desktop)
        })
    };
    let dock = CFString::from_str("Dock");
    assert!(check(&dock, 20, desktop));
    assert!(!check(&dock, 20, menu));
    assert!(!check(&dock, 0, desktop));
    assert!(!is_system_backdrop(
        Some(&dock),
        Some(&other),
        Some(20),
        desktop,
        || Some(desktop)
    ));
    assert!(check(&agent, 26, desktop));
    assert!(!check(&agent, 26, menu));
    assert!(!check(&agent, 0, desktop));
    assert!(!check(&other, 26, desktop));
    assert!(!is_system_backdrop(
        Some(&agent),
        None,
        Some(26),
        desktop,
        || None
    ));
}

fn window_at(point: Pos2, required: Option<u32>, include_controls: bool) -> Option<(u32, i32)> {
    let point = CGPoint::new(point.x.into(), point.y.into());
    let list = CGWindowListCopyWindowInfo(
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
        0,
    )?;
    // SAFETY: The Window Server list contains retained Core Foundation dictionaries.
    let list: CFRetained<CFArray<CFType>> = unsafe { CFRetained::cast_unchecked(list) };
    let owner = CFString::from_str("kCGWindowOwnerPID");
    let number = CFString::from_str("kCGWindowNumber");
    let bounds = CFString::from_str("kCGWindowBounds");
    let alpha = CFString::from_str("kCGWindowAlpha");
    let sharing = CFString::from_str("kCGWindowSharingState");
    let name = CFString::from_str("kCGWindowName");
    let owner_name = CFString::from_str("kCGWindowOwnerName");
    let indicator = CFString::from_str("StatusIndicator");
    let layer = CFString::from_str("kCGWindowLayer");
    let server = CFString::from_str("Window Server");
    let controls = CFString::from_str(&format!("{} Scroll — 0", crate::branding::NAME));
    let own_pid = std::process::id() as i32;
    list.iter().find_map(|entry| {
        let entry = entry.downcast::<CFDictionary>().ok()?;
        // SAFETY: Window Server window dictionaries have CFString keys and CFType values.
        let entry: CFRetained<CFDictionary<CFString, CFType>> =
            unsafe { CFRetained::cast_unchecked(entry) };
        let pid = entry.get(&owner)?.downcast::<CFNumber>().ok()?.as_i32()?;
        let id = entry.get(&number)?.downcast::<CFNumber>().ok()?.as_i64()?;
        let id = u32::try_from(id).ok()?;
        if required.is_some_and(|required| required != id) {
            return None;
        }
        // A window may have no title at all (including during a redraw).
        // The ID and owner, not the optional title, identify the target.
        let name = entry.get(&name).and_then(|n| n.downcast::<CFString>().ok());
        if pid == own_pid {
            // The previews and borders are click-through, but the toolbar can
            // intercept a wheel event if the selected content sits below it.
            if !include_controls || name.as_ref() != Some(&controls) {
                return None;
            }
        } else if entry.get(&sharing)?.downcast::<CFNumber>().ok()?.as_i32()? == 0
            || (name.as_ref() == Some(&indicator)
                && entry.get(&owner_name)?.downcast::<CFString>().ok()? == server)
        {
            // Match the capture picker, which skips non-shareable surfaces
            // and Window Server status indicators.
            return None;
        }
        if entry
            .get(&alpha)
            .and_then(|n| n.downcast::<CFNumber>().ok()?.as_f64())
            == Some(0.)
        {
            return None;
        }
        let bounds = entry.get(&bounds)?.downcast::<CFDictionary>().ok()?;
        let mut rect = CGRect::default();
        // SAFETY: `bounds` is retained and the output rectangle is writable.
        if !unsafe { CGRectMakeWithDictionaryRepresentation(Some(&bounds), &mut rect) }
            || !CGRectContainsPoint(rect, point)
            || rect.size.width < 40.
            || rect.size.height < 40.
        {
            return None;
        }
        if is_system_backdrop(
            entry
                .get(&owner_name)
                .and_then(|n| n.downcast::<CFString>().ok())
                .as_deref(),
            name.as_deref(),
            entry
                .get(&layer)
                .and_then(|n| n.downcast::<CFNumber>().ok()?.as_i32()),
            rect,
            || screen_at(point),
        ) {
            return None;
        }
        Some((id, pid))
    })
}

fn move_step(
    window: u32,
    pid: i32,
    point: Pos2,
    bar: Option<&Scrollbar>,
    value: &CFString,
    step: &Step,
    route_under_pointer: bool,
) -> Result<bool, String> {
    if step.stop.load(Ordering::Acquire) {
        return Ok(false);
    }
    match window_at(point, None, false) {
        Some(target) if target == (window, pid) => {}
        Some((_, owner)) if owner == pid => {
            return Err(
                "Another window of the same app covers the scroll point. Move it, then Resume."
                    .into(),
            );
        }
        Some((_, owner)) => {
            let app = NSRunningApplication::runningApplicationWithProcessIdentifier(owner)
                .and_then(|app| app.localizedName())
                .map_or_else(|| "Another app".to_owned(), |name| name.to_string());
            return Err(format!(
                "{app} covers the scroll point. Move it, then Resume."
            ));
        }
        None => {
            return Err(
                "The selected point is outside an available window. Choose Manual or Done.".into(),
            );
        }
    }
    if !route_under_pointer
        && let Some((bar, _)) = bar
        && let Some(current) = number(bar, value)
    {
        let limit = CFString::from_str(if step.direction.sign() < 0 {
            "AXMinValue"
        } else {
            "AXMaxValue"
        });
        let limit = number(bar, &limit);
        // A hidden or stale scrollbar may report its limit while the document
        // under the selection can still scroll. Verify with a wheel step.
        if let Some(next) = scrollbar_step(
            current,
            limit,
            number(bar, &CFString::from_str("AXValueIncrement")),
            step.direction,
        ) {
            if step.stop.load(Ordering::Acquire) {
                return Ok(false);
            }
            let next = CFNumber::new_f64(next);
            // SAFETY: The retained AX element and value live through the call.
            match unsafe { AXUIElementSetAttributeValue(bar, value, &next) } {
                0 => return Ok(true),
                // Unsupported attribute or operation. Fall back to a wheel step.
                -25205 | -25208 | -25201 => {}
                _ => return Err("The scrollbar did not respond. Choose Manual or Done.".into()),
            }
        }
    }
    if !CGPreflightPostEventAccess() {
        return Err(
            "Allow Bediz in Privacy & Security → Accessibility, then Resume or choose Manual."
                .into(),
        );
    }
    let (unit, amount) = if route_under_pointer {
        (CGScrollEventUnit::Line, (step.points / 45).clamp(1, 2))
    } else {
        (CGScrollEventUnit::Pixel, step.points)
    };
    let delta = -step.direction.sign() * amount;
    // Excel accepts Shift + vertical wheel input as horizontal scrolling.
    // Use it only after a native horizontal step left the sheet unchanged.
    let excel_horizontal = route_under_pointer
        && step.direction.horizontal()
        && NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
            .and_then(|app| app.bundleIdentifier())
            .is_some_and(|id| id.to_string() == "com.microsoft.Excel");
    let (vertical, horizontal) = if step.direction.horizontal() && !excel_horizontal {
        (0, delta)
    } else {
        (delta, 0)
    };
    let event = CGEvent::new_scroll_wheel_event2(None, unit, 2, vertical, horizontal, 0)
        .ok_or("Could not send a scroll step. Choose Manual or Done.")?;
    CGEvent::set_location(Some(&event), CGPoint::new(point.x.into(), point.y.into()));
    CGEvent::set_flags(
        Some(&event),
        if excel_horizontal {
            CGEventFlags::MaskShift
        } else {
            CGEventFlags::empty()
        },
    );
    // Let the window server route the wheel as ordinary input at the chosen
    // point. A process-targeted event does not reliably reach Excel's grid.
    // Include Bediz in this final hit test because its controls can take clicks.
    if window_at(point, None, true) != Some((window, pid)) {
        return Err("Keep the selected content visible, then Resume auto-scroll.".into());
    }
    if step.stop.load(Ordering::Acquire) {
        return Ok(false);
    }
    if route_under_pointer {
        return post_wheel_under_pointer(window, pid, point, &event, &step.stop);
    }
    CGEvent::post(CGEventTapLocation::SessionEventTap, Some(&event));
    Ok(true)
}

fn scrollbar_step(
    current: f64,
    limit: Option<f64>,
    increment: Option<f64>,
    direction: ScrollDirection,
) -> Option<f64> {
    let sign = f64::from(direction.sign());
    let increment = increment.filter(|n| n.is_finite() && *n > 0.)?;
    let distance = limit.map_or(increment, |end| sign * (end - current));
    (distance.is_finite() && distance > 0.).then(|| current + sign * increment.min(distance))
}

#[test]
fn auto_scroll_uses_wheel_for_stale_or_missing_scrollbar_limits_and_increments() {
    use ScrollDirection::*;
    for (direction, limit) in [(Up, 0.), (Left, 0.), (Down, 1.), (Right, 1.)] {
        assert_eq!(
            scrollbar_step(limit, Some(limit), Some(0.1), direction),
            None
        );
        assert_eq!(scrollbar_step(0.5, Some(limit), None, direction), None);
        assert_eq!(scrollbar_step(0.5, Some(limit), Some(0.), direction), None);
        assert_eq!(
            scrollbar_step(0.5, Some(limit), Some(0.6), direction),
            Some(limit)
        );
        assert_eq!(
            scrollbar_step(0.5, None, Some(0.1), direction),
            Some(0.5 + f64::from(direction.sign()) * 0.1)
        );
    }
}

fn post_wheel_under_pointer(
    window: u32,
    pid: i32,
    point: Pos2,
    event: &CGEvent,
    stop: &AtomicBool,
) -> Result<bool, String> {
    const INACTIVE_TARGET: &str =
        "No movement. Choose Done at the end, or bring the window forward and Resume.";
    let workspace = NSWorkspace::sharedWorkspace();
    let foreground = || {
        workspace
            .frontmostApplication()
            .map(|app| app.processIdentifier())
    };
    if foreground() == Some(std::process::id() as i32)
        && let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
        && !stop.load(Ordering::Acquire)
        && app.activateWithOptions(objc2_app_kit::NSApplicationActivationOptions::empty())
    {
        for _ in 0..4 {
            if app.isActive() || stop.load(Ordering::Acquire) {
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    }
    if stop.load(Ordering::Acquire) {
        return Ok(false);
    }
    if foreground() != Some(pid) || window_at(point, None, true) != Some((window, pid)) {
        return Err(INACTIVE_TARGET.into());
    }

    // Some applications determine the scrolling pane from the actual pointer
    // position. Move it only for dispatch and restore it unless the user moved it.
    let cursor =
        super::desktop_pointer().ok_or("Auto-scroll could not read the pointer position.")?;
    let position = |p: Pos2| CGPoint::new(p.x.into(), p.y.into());
    let move_pointer = cursor.distance(point) > 1.;
    if move_pointer && CGWarpMouseCursorPosition(position(point)) != CGError::Success {
        return Err("Auto-scroll could not reach the selected area. Choose Manual or Done.".into());
    }
    let posted =
        !stop.load(Ordering::Acquire) && window_at(point, None, true) == Some((window, pid));
    if posted {
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(event));
        std::thread::sleep(Duration::from_millis(44));
    }
    if move_pointer && super::desktop_pointer().is_some_and(|current| current.distance(point) <= 1.)
    {
        CGWarpMouseCursorPosition(position(cursor));
    }
    if !posted && !stop.load(Ordering::Acquire) {
        return Err(INACTIVE_TARGET.into());
    }
    Ok(posted)
}

fn find_scrollbars(pid: i32, point: Pos2, horizontal: bool) -> Option<[Option<Scrollbar>; 2]> {
    // SAFETY: AX creates a retained application object for this PID.
    let app = unsafe { CFRetained::from_raw(AXUIElementCreateApplication(pid)?) };
    let mut hit = None;
    // SAFETY: The app is retained and `hit` is a writable out parameter.
    unsafe {
        AXUIElementSetMessagingTimeout(&app, 0.05);
        if AXUIElementCopyElementAtPosition(&app, point.x, point.y, &mut hit) != 0 {
            return None;
        }
    }
    // SAFETY: A successful Copy call returns a retained AX element.
    let mut element = unsafe { CFRetained::from_raw(hit?) };
    let window = attribute(&element, &CFString::from_str("AXWindow"));
    let axis = usize::from(!horizontal);
    let names = [
        CFString::from_str("AXHorizontalScrollBar"),
        CFString::from_str("AXVerticalScrollBar"),
    ];
    let parent = CFString::from_str("AXParent");
    let value = CFString::from_str("AXValue");
    let deadline = Instant::now() + Duration::from_millis(320);
    for _ in 0..10 {
        if Instant::now() >= deadline {
            return None;
        }
        if let Some(bar) = attribute(&element, &names[axis])
            && let Some(position) = number(&bar, &value)
        {
            let paired = attribute(&element, &names[1 - axis]).and_then(|bar| {
                let position = number(&bar, &value)?;
                Some((bar, position))
            });
            let mut bars = [None, None];
            bars[axis] = Some((bar, position));
            bars[1 - axis] = paired;
            return Some(bars);
        }
        let Some(next) = attribute(&element, &parent) else {
            break;
        };
        element = next;
    }

    // Some windows publish the scrollbar as a sibling of the document.
    // Search only this window and refuse to guess between two controls.
    let mut queue = VecDeque::from([window?]);
    let role = CFString::from_str("AXRole");
    let orientation = CFString::from_str("AXOrientation");
    let children = CFString::from_str("AXChildren");
    let scrollbar_role = CFString::from_str("AXScrollBar");
    let preferred_orientation = CFString::from_str(if horizontal {
        "AXHorizontalOrientation"
    } else {
        "AXVerticalOrientation"
    });
    let mut found = None;
    for _ in 0..32 {
        let Some(node) = queue.pop_front() else {
            return found.map(|bar| {
                let mut bars = [None, None];
                bars[axis] = Some(bar);
                bars
            });
        };
        if Instant::now() >= deadline {
            break;
        }
        let Some(node_role) = attribute(&node, &role).and_then(|r| r.downcast::<CFString>().ok())
        else {
            continue;
        };
        if node_role == scrollbar_role {
            if attribute(&node, &orientation)
                .and_then(|r| r.downcast::<CFString>().ok())
                .as_ref()
                == Some(&preferred_orientation)
                && let Some(position) = number(&node, &value)
            {
                if found.is_some() {
                    return None;
                }
                found = Some((node, position));
            }
        } else if matches!(
            node_role.to_string().as_str(),
            "AXWindow" | "AXGroup" | "AXScrollArea" | "AXSplitGroup" | "AXLayoutArea"
        ) {
            let mut items = None;
            // SAFETY: Node is an AX element, and this bounds the number of
            // retained children returned even for very large sheets.
            if unsafe { AXUIElementCopyAttributeValues(&node, &children, 0, 18, &mut items) } == 0
                && let Some(items) = items
            {
                // SAFETY: Successful Copy returns a retained CFArray of AX elements.
                queue.extend(unsafe { CFRetained::from_raw(items) }.iter());
            }
        }
    }
    None
}

fn attribute(element: &CFType, name: &CFString) -> Option<CFRetained<CFType>> {
    // SAFETY: The element's type ID is compared before passing it to AX.
    if CFGetTypeID(Some(element)) != unsafe { AXUIElementGetTypeID() } {
        return None;
    }
    let mut result = None;
    // SAFETY: `result` is a writable out parameter; Copy transfers ownership.
    (unsafe { AXUIElementCopyAttributeValue(element, name, &mut result) } == 0)
        .then(|| result.map(|value| unsafe { CFRetained::from_raw(value) }))
        .flatten()
}

fn number(element: &CFType, name: &CFString) -> Option<f64> {
    attribute(element, name)?
        .downcast::<CFNumber>()
        .ok()?
        .as_f64()
        .filter(|n| n.is_finite())
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C-unwind" {
    fn AXIsProcessTrusted() -> bool;
    fn AXUIElementGetTypeID() -> usize;
    fn AXUIElementCreateApplication(pid: i32) -> Option<NonNull<CFType>>;
    fn AXUIElementSetMessagingTimeout(element: &CFType, timeout: f32) -> i32;
    fn AXUIElementCopyElementAtPosition(
        element: &CFType,
        x: f32,
        y: f32,
        result: &mut Option<NonNull<CFType>>,
    ) -> i32;
    fn AXUIElementCopyAttributeValue(
        element: &CFType,
        attribute: &CFString,
        result: &mut Option<NonNull<CFType>>,
    ) -> i32;
    fn AXUIElementSetAttributeValue(element: &CFType, attribute: &CFString, value: &CFType) -> i32;
    fn AXUIElementCopyAttributeValues(
        element: &CFType,
        attribute: &CFString,
        index: isize,
        maximum: isize,
        result: &mut Option<NonNull<CFArray<CFType>>>,
    ) -> i32;
}
