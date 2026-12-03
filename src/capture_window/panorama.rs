//! Scroll signals and explicit steps for the selected window.
use crate::scroll_capture::{PanSample, ScrollDirection};
use block2::RcBlock;
use eframe::egui::{Pos2, Rect};
use objc2::{MainThreadMarker, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{NSEvent, NSEventMask, NSEventType};
use objc2_core_foundation::{
    CFArray, CFDictionary, CFGetTypeID, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect,
};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGPreflightPostEventAccess, CGRectContainsPoint,
    CGRectMakeWithDictionaryRepresentation, CGScrollEventUnit, CGWindowListCopyWindowInfo,
    CGWindowListOption,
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
    scrollbars: Arc<[AtomicU64; 2]>,
    commands: Option<mpsc::Sender<Step>>,
}

struct Step {
    direction: ScrollDirection,
    points: i32,
    stop: Arc<AtomicBool>,
    result: mpsc::Sender<Result<bool, String>>,
}

impl Signals {
    pub(crate) fn can_step(&self) -> bool {
        self.commands.is_some()
    }

    pub(crate) fn start(window: Option<u32>, bounds: Rect, horizontal: bool) -> Option<Self> {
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
        let scrollbars = Arc::new(std::array::from_fn(|_| AtomicU64::new(f64::NAN.to_bits())));
        let commands = window.and_then(|id| {
            // SAFETY: This is a read-only permission check and shows no prompt.
            if !unsafe { AXIsProcessTrusted() } {
                return None;
            }
            let (tx, rx) = mpsc::channel();
            let samples = scrollbars.clone();
            std::thread::Builder::new()
                .name("panorama-scrollbars".into())
                .spawn(move || {
                    watch_scrollbars(id, bounds.center(), horizontal, samples, rx);
                })
                .ok()?;
            Some(tx)
        });
        Some(Self {
            monitor,
            gesture,
            scrollbars,
            commands,
        })
    }

    pub(crate) fn stepper(
        &self,
    ) -> impl Fn(ScrollDirection, i32, Arc<AtomicBool>) -> Result<bool, String> + Send + 'static
    {
        let commands = self.commands.clone();
        move |direction, points, stop| {
            let Some(commands) = &commands else {
                return Err("Auto-scroll needs a visible window and Bediz Accessibility access. Manual panning is available.".into());
            };
            let (result, reply) = mpsc::channel();
            commands
                .send(Step {
                    direction,
                    points,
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
                let value = f64::from_bits(scrollbars[axis].load(Ordering::Relaxed));
                value.is_finite().then_some(value)
            };
            PanSample {
                scrollbar: position(0),
                vertical_scrollbar: position(1),
                gesture: gesture.load(Ordering::Relaxed),
            }
        }
    }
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
    point: Pos2,
    horizontal: bool,
    samples: Arc<[AtomicU64; 2]>,
    commands: mpsc::Receiver<Step>,
) {
    let Some(pid) = window_at(point)
        .filter(|(id, _)| *id == window)
        .map(|(_, pid)| pid)
    else {
        return;
    };
    let bars = find_scrollbars(pid, point, horizontal).unwrap_or_default();
    let value = CFString::from_str("AXValue");
    loop {
        for (bar, sample) in bars.iter().zip(samples.iter()) {
            let position = bar.as_ref().map_or(f64::NAN, |(bar, origin)| {
                number(bar, &value).map_or(f64::NAN, |current| current - origin)
            });
            sample.store(position.to_bits(), Ordering::Relaxed);
        }
        match commands.recv_timeout(Duration::from_millis(90)) {
            Ok(step) => {
                let axis = usize::from(!step.direction.horizontal());
                let result = move_step(window, pid, point, bars[axis].as_ref(), &value, &step);
                let _ = step.result.send(result);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn window_at(point: Pos2) -> Option<(u32, i32)> {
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
    list.iter().find_map(|entry| {
        let entry = entry.downcast::<CFDictionary>().ok()?;
        // SAFETY: Window Server window dictionaries have CFString keys and CFType values.
        let entry: CFRetained<CFDictionary<CFString, CFType>> =
            unsafe { CFRetained::cast_unchecked(entry) };
        let pid = entry.get(&owner)?.downcast::<CFNumber>().ok()?.as_i32()?;
        if pid == std::process::id() as i32
            || entry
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
        {
            return None;
        }
        let number = entry.get(&number)?.downcast::<CFNumber>().ok()?.as_i64()?;
        Some((u32::try_from(number).ok()?, pid))
    })
}

fn move_step(
    window: u32,
    pid: i32,
    point: Pos2,
    bar: Option<&Scrollbar>,
    value: &CFString,
    step: &Step,
) -> Result<bool, String> {
    if step.stop.load(Ordering::Acquire) {
        return Ok(false);
    }
    if window_at(point) != Some((window, pid)) {
        return Err("Bring the selected window back into view, then Resume.".into());
    }
    if let Some((bar, _)) = bar
        && let Some(current) = number(bar, value)
    {
        let limit = CFString::from_str(if step.direction.sign() < 0 {
            "AXMinValue"
        } else {
            "AXMaxValue"
        });
        let limit = number(bar, &limit);
        let sign = f64::from(step.direction.sign());
        let remaining = limit.map(|limit| sign * (limit - current));
        if remaining.is_some_and(|remaining| remaining <= 0.) {
            return Err("End of the scrollbar. Choose Done to keep the capture.".into());
        }
        // Use the app's own single increment when provided. A fraction of
        // the full scrollbar range could jump hundreds of spreadsheet columns.
        if let Some(increment) = number(bar, &CFString::from_str("AXValueIncrement"))
            && increment > 0.
        {
            let next = current + sign * remaining.map_or(increment, |left| left.min(increment));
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
            "Enable Accessibility access for Bediz to use auto-scroll, or choose Manual.".into(),
        );
    }
    let delta = -step.direction.sign() * step.points;
    let (vertical, horizontal) = if step.direction.horizontal() {
        (0, delta)
    } else {
        (delta, 0)
    };
    let event = CGEvent::new_scroll_wheel_event2(
        None,
        CGScrollEventUnit::Pixel,
        2,
        vertical,
        horizontal,
        0,
    )
    .ok_or("Could not send a scroll step. Choose Manual or Done.")?;
    CGEvent::set_location(Some(&event), CGPoint::new(point.x.into(), point.y.into()));
    CGEvent::set_flags(Some(&event), CGEventFlags::empty());
    for field in [
        CGEventField::MouseEventWindowUnderMousePointer,
        CGEventField::MouseEventWindowUnderMousePointerThatCanHandleThisEvent,
    ] {
        CGEvent::set_integer_value_field(Some(&event), field, i64::from(window));
    }
    if step.stop.load(Ordering::Acquire) {
        return Ok(false);
    }
    CGEvent::post_to_pid(pid, Some(&event));
    Ok(true)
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
