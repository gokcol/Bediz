use std::ptr::NonNull;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSWindow, NSWindowWillCloseNotification};
use objc2_foundation::{NSNotification, NSNotificationCenter};

pub(crate) fn install(capture_prefix: String, scroll_prefix: String) {
    let close = RcBlock::new(move |note: NonNull<NSNotification>| {
        if MainThreadMarker::new().is_none() {
            return;
        }
        // SAFETY: NotificationCenter supplies a live notification for this call.
        let note = unsafe { note.as_ref() };
        let Some(window) = note
            .object()
            .and_then(|object| object.downcast::<NSWindow>().ok())
        else {
            return;
        };
        let title = window.title().to_string();
        if (title.starts_with(&capture_prefix) || title.starts_with(&scroll_prefix))
            && let Some(view) = window.contentView()
        {
            // winit closes the native window after eframe retires its viewport.
            // The content view can still own the Metal layer and its full-size
            // drawables. Release the backing here, even if AppKit keeps the view.
            view.setWantsLayer(false);
            view.setLayer(None);
        }
    });
    // SAFETY: The block owns only strings and checks main-thread access before
    // touching AppKit. NotificationCenter retains it for the life of the process.
    unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSWindowWillCloseNotification),
            None,
            None,
            &close,
        );
    }
}
