#![cfg(all(target_os = "macos", debug_assertions))]

#[test]
#[ignore = "needs an unlocked graphical Mac and a signed debug Bediz with Screen Recording access"]
fn real_captures_release_display_buffers() {
    use std::time::{Duration, Instant};

    let app = std::env::var_os("BEDIZ_CAPTURE_TEST_APP")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "target/bundle/debug/Bediz.app".into());
    let count = std::env::var("BEDIZ_CAPTURE_TEST_COUNT")
        .map(|n| n.parse::<u64>().expect("Capture count must be numeric"))
        .unwrap_or(5);
    assert!(
        (1..=100).contains(&count),
        "Capture count must be between 1 and 100"
    );
    let scratch = tempfile::tempdir().expect("Create a temporary capture library");
    let mut child = std::process::Command::new(app.join("Contents/MacOS/Bediz"))
        .arg("--demo")
        .env("BEDIZ_CAPTURE_TEST_DIR", scratch.path())
        // Keep a generous limit for unoptimized debug builds. Performance runs
        // with an optimized debug bundle can pass a tighter hardware budget.
        .env(
            "BEDIZ_CAPTURE_MAX_MS",
            std::env::var("BEDIZ_CAPTURE_MAX_MS").unwrap_or_else(|_| "3000".into()),
        )
        .env("MYIMAGE_RECOVERY_DIR", scratch.path().join("recovery"))
        .spawn()
        .expect("Launch the signed debug Bediz bundle");
    let deadline = Instant::now() + Duration::from_secs(15 + count * 12);
    let status = loop {
        if let Some(status) = child.try_wait().expect("Check the capture test process") {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("On-screen capture test timed out");
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(
        status.success(),
        "On-screen capture test exited with {status}"
    );
}
