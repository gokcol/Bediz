use std::{cell::RefCell, ptr::NonNull, time::Duration};

use block2::RcBlock;
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{NSWindow, NSWindowWillCloseNotification};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSSize};
use objc2_metal::MTLDrawable;
use objc2_quartz_core::{CALayer, CAMetalLayer, CATransaction};

thread_local! {
    static RENDER_QUEUE: RefCell<Option<(wgpu::Device, wgpu::Queue)>> = const { RefCell::new(None) };
}

pub(super) fn set_render_queue(device: wgpu::Device, queue: wgpu::Queue) {
    RENDER_QUEUE.replace(Some((device, queue)));
}

fn finish_pending_presentations() {
    RENDER_QUEUE.with_borrow(|render| {
        let Some((device, queue)) = render else {
            return;
        };
        // Metal presents in a separate queue submission from rendering. A
        // fence submitted here also covers the drag's final presentation.
        let fence = queue.submit([]);
        if let Err(error) = device.poll(wgpu::PollType::Wait {
            submission_index: Some(fence),
            timeout: Some(Duration::from_millis(150)),
        }) {
            log::debug!("Could not finish capture overlay presentations: {error}");
        }
    });
}

fn retire_metal_layers(layer: Retained<CALayer>) {
    // SAFETY: Walk the retained layer hierarchy on AppKit's main thread.
    if let Some(children) = unsafe { layer.sublayers() } {
        for child in children {
            retire_metal_layers(child);
        }
    }
    if let Ok(metal) = layer.downcast::<CAMetalLayer>() {
        // Core Animation can keep the last displayed drawable after the Metal
        // pool is invalidated. Replace it with a pixel before detaching the layer.
        if metal.device().is_some() {
            finish_pending_presentations();
            metal.setDrawableSize(NSSize::new(1., 1.));
            metal.setPresentsWithTransaction(true);
            metal.setAllowsNextDrawableTimeout(true);
            if let Some(drawable) = metal.nextDrawable() {
                drawable.present();
                CATransaction::flush();
            }
        }
        metal.removeFromSuperlayer();
        metal.setHidden(true);
        // SAFETY: Null removes the last presented contents from a retired layer.
        unsafe { metal.setContents(None) };
        metal.setDevice(None);
    }
}

pub(super) fn retire_window_buffers(window: &NSWindow) {
    if let Some(layer) = window.contentView().and_then(|view| view.layer()) {
        retire_metal_layers(layer);
        CATransaction::flush();
    }
}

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
            retire_window_buffers(&window);
            view.setWantsLayer(false);
            view.setLayer(None);
            CATransaction::flush();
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
