#[cfg(target_os = "macos")]
#[allow(
    dead_code,
    reason = "This test exercises AppKit teardown without a wgpu renderer"
)]
#[path = "../src/capture_window/macos_texture_cleanup.rs"]
mod macos_texture_cleanup;

#[cfg(target_os = "macos")]
fn main() {
    use objc2::{MainThreadMarker, rc::Weak, rc::autoreleasepool};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSWindow,
        NSWindowStyleMask,
    };
    use objc2_foundation::{NSDate, NSPoint, NSRect, NSRunLoop, NSSize, NSString};
    use objc2_quartz_core::{CAMetalLayer, CATransaction};

    let mtm = MainThreadMarker::new().expect("AppKit test must run on the main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Prohibited);
    macos_texture_cleanup::install("Bediz Capture — ".into(), "Bediz Scroll — ".into());

    let close_with_retained_view = |title: &str| {
        autoreleasepool(|_| {
            // SAFETY: Run on the main thread and disable AppKit's release-on-
            // close before closing the retained window from Rust.
            let window = unsafe {
                let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                    mtm.alloc(),
                    NSRect::new(NSPoint::ZERO, NSSize::new(100., 100.)),
                    NSWindowStyleMask::Borderless,
                    NSBackingStoreType::Buffered,
                    true,
                );
                window.setReleasedWhenClosed(false);
                window
            };
            window.setTitle(&NSString::from_str(title));
            let view = window.contentView().expect("Window has a content view");
            view.setWantsLayer(true);
            let metal = CAMetalLayer::new();
            view.layer().unwrap().addSublayer(&metal);
            let layer = Weak::from_retained(&metal);
            window.close();
            (view, layer)
        })
    };

    let editor = close_with_retained_view("Bediz");
    let overlays: Vec<_> = (0..5)
        .flat_map(|_| ["Bediz Capture — Test [1]", "Bediz Scroll — 0"])
        .map(close_with_retained_view)
        .collect();

    CATransaction::flush();
    NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.1));
    assert!(editor.1.load().is_some(), "The editor's layer was detached");
    assert!(
        overlays.iter().all(|(_, layer)| layer.load().is_none()),
        "A closed capture or scrolling overlay retained its layer"
    );
    println!(
        "Ten closed capture overlays released their Metal layers while their views stayed alive."
    );
}

#[cfg(not(target_os = "macos"))]
fn main() {}
