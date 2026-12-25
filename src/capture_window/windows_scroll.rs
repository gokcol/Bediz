//! Direct one wheel message to the visible control at the selected point.
//! Never move the pointer, bring an app forward, or inject a global wheel event.
use crate::scroll_capture::{PanSample, ScrollDirection};
use eframe::egui::Rect;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, POINT, WPARAM},
    UI::WindowsAndMessaging::{
        GA_ROOT, GetAncestor, GetWindowThreadProcessId, IsWindowVisible, SMTO_ABORTIFHUNG,
        SMTO_BLOCK, SMTO_ERRORONEXIT, SendMessageTimeoutW, WHEEL_DELTA, WM_MOUSEHWHEEL,
        WM_MOUSEWHEEL, WindowFromPoint,
    },
};

#[derive(Clone, Copy)]
pub(crate) struct Signals {
    window: u32,
    owner: u32,
    point: POINT,
}

fn pid(hwnd: HWND) -> Option<u32> {
    let mut owner = 0;
    // SAFETY: This is a read-only query. The process ID output lives through the call.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut owner)) };
    (owner != 0 && owner != std::process::id()).then_some(owner)
}

impl Signals {
    pub(crate) fn start(window: Option<u32>, bounds: Rect, _: bool, _: bool) -> Option<Self> {
        let window = window?;
        let owner = pid(HWND(window as usize as _))?;
        let center = bounds.center();
        if !bounds.is_positive() || !center.is_finite() {
            return None;
        }
        let point = POINT {
            x: center.x.round() as i32,
            y: center.y.round() as i32,
        };
        // Wheel messages encode signed desktop coordinates in two 16-bit words.
        i16::try_from(point.x).ok()?;
        i16::try_from(point.y).ok()?;
        Some(Self {
            window,
            owner,
            point,
        })
    }

    pub(crate) fn can_step(&self) -> bool {
        true
    }

    pub(crate) fn sampler(&self) -> impl Fn() -> PanSample + Send + 'static {
        PanSample::default
    }

    pub(crate) fn stepper(
        &self,
    ) -> impl Fn(ScrollDirection, i32, bool, Arc<AtomicBool>) -> Result<bool, String> + Send + 'static
    {
        let target = *self;
        move |direction, _, retry, stop| {
            if stop.load(Ordering::Acquire) {
                return Ok(false);
            }
            // Do not repeat a wheel event to an unresponsive Windows control.
            // The separate fallback route is specific to macOS.
            if retry {
                return Err("No movement detected. Choose Done at the end, or try Manual.".into());
            }
            let (message, wheel, position) = wheel_message(direction, target.point);
            // SAFETY: Recheck ownership and visibility each time. Both parameters
            // are scalar wheel data. Bound the wait for an unresponsive receiver.
            unsafe {
                let child = WindowFromPoint(target.point);
                let root = GetAncestor(child, GA_ROOT);
                if root.0 as u32 != target.window
                    || pid(root) != Some(target.owner)
                    || pid(child).is_none()
                    || !IsWindowVisible(root).as_bool()
                {
                    return Err(
                        "Keep the selected window visible, then Resume or choose Manual.".into(),
                    );
                }
                if stop.load(Ordering::Acquire) {
                    return Ok(false);
                }
                if SendMessageTimeoutW(
                    child,
                    message,
                    wheel,
                    position,
                    SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT,
                    250,
                    None,
                )
                .0 == 0
                {
                    return Err(
                        "The window did not accept the scroll. Choose Manual or Done.".into(),
                    );
                }
            }
            Ok(true)
        }
    }
}

fn wheel_message(direction: ScrollDirection, point: POINT) -> (u32, WPARAM, LPARAM) {
    // A positive horizontal wheel moves right, a positive vertical wheel moves up.
    let (message, sign) = if direction.horizontal() {
        (WM_MOUSEHWHEEL, direction.sign())
    } else {
        (WM_MOUSEWHEEL, -direction.sign())
    };
    let delta = (sign * WHEEL_DELTA as i32) as u16;
    let coords = u32::from(point.x as u16) | (u32::from(point.y as u16) << 16);
    (
        message,
        WPARAM(usize::from(delta) << 16),
        LPARAM(coords as isize),
    )
}

#[cfg(test)]
#[test]
fn scroll_wheel_targets_use_signed_desktop_positions_and_no_modifiers() {
    use ScrollDirection::*;
    for (direction, message, delta) in [
        (Down, WM_MOUSEWHEEL, -120),
        (Up, WM_MOUSEWHEEL, 120),
        (Left, WM_MOUSEHWHEEL, -120),
        (Right, WM_MOUSEHWHEEL, 120),
    ] {
        let (msg, wheel, location) = wheel_message(direction, POINT { x: -843, y: -49 });
        assert_eq!(msg, message);
        assert_eq!((wheel.0 >> 16) as i16, delta);
        assert_eq!(wheel.0 & 0xffff, 0);
        assert_eq!(location.0 as i16, -843);
        assert_eq!((location.0 >> 16) as i16, -49);
    }
}
