# Bediz performance checks

## Automated checks

Run `cargo test --locked --workspace --all-targets` on Mac and Windows. The regular tests use temporary files and synthetic scenes. They check outcomes and the amount of work performed, so a slower machine can run the same tests. macOS export tests need access to the system HEIF encoder.

| Area | Regression checks |
| --- | --- |
| Albums | Keep the unchanged ZIP records, reopen edited pages, remove old content, reject a stale writer, preserve the previous file after an interrupted save or simulated disk-full error. |
| Library | Search 50,000 entries without sorting again or rebuilding the calendar. Check date, favorite, time and Unicode searches. Extend and reverse a Shift range near the end of the list without walking it again. |
| Capture | Simulate slow, failed and missing monitors. Verify screen order, a visible choice after partial full-screen discovery, cancellation and the fixed display preference. |
| Scrolling | Verify exact output pixels, existing buffer addresses, retained strip sizes, window rollback and allocation growth over 128 Panorama steps. |
| Video | Reject an oversized edit while keeping the previous timeline. Test a presenter feed stopping and restarting on Mac. Keep Quick Preview bounded to ten seconds across cuts and a synthetic 30-minute timeline on Windows. |

Run the heavier benchmarks separately on an idle machine. Use the same profile and drive to compare two builds.

```sh
cargo test --locked --bin myimage -- --ignored --nocapture --test-threads=1 benchmark_album_metadata_save benchmark_large_scroll
cargo test --locked --bin myimage -- --nocapture --test-threads=1 large_library_reuses_order
```

The album benchmark compares a full archive rewrite to changing the title on a 256-capture album. On APFS the temporary copy can share original blocks. Other volumes may need space for another full album. No extra copy is retained on success.

The scroll benchmark begins after overlap detection. It adds 30 strips and checks the 12,000 × 2,000 result. The strip byte count excludes the viewport, final output, allocator overhead and GPU memory. The Library timer includes seven cached filters and excludes initial indexing, thumbnail loading and drawing.

## Desktop checks

On an unlocked Mac with a signed debug bundle and Screen Recording access, the opt-in command below runs 50 real captures and checks native overlay latency and graphics buffers after each one. It stores screenshots in a temporary library. Use a disposable test desktop without private information. Omit the count for the shorter five-capture run.

```sh
BEDIZ_CAPTURE_TEST_COUNT=50 cargo test --locked --test macos_capture_buffers -- --ignored --nocapture
```

For release testing, run these checks on dedicated hardware and record the operating system, display scaling, storage type and build number with the results.

1. Reconnect a second monitor during a capture delay. Test Any display and a specific display separately. Verify the shortcut only captures the intended desktop.
2. Create a disposable album and append 100 captures. Measure the first and last ten saves. Rename and reopen the album, then verify the first and last pages.
3. In a generated spreadsheet, scroll both ways with fixed edges. Check the first and last row, seams and repeated headers. Record peak memory and the time from Finish to opening in the editor.
4. Record 30 minutes of a 4K test pattern with audio. Track resident memory, frame gaps, stop time and playback sync. On Mac interrupt the camera source and check the warning, continued screen capture and subsequent camera recovery.
5. On Windows compare Quick Preview and Full Preview around a cut. Export the entire edit and verify duration and annotations outside the preview range.
