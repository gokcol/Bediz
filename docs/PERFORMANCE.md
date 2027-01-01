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
cargo test --locked --bin myimage -- --ignored --nocapture --test-threads=1 benchmark_album_metadata_save benchmark_large_scroll benchmark_smart_album_storage measure_thumbnail_reuse
cargo test --locked --bin myimage -- --nocapture --test-threads=1 large_library_reuses_order
cargo test --locked --bin myimage -- --ignored --nocapture --test-threads=1 measure_opening_pipeline measure_strip_prefetch measure_library_frame_cost
```

The Smart Album workload combines type, age and filename filters on 50,000 entries. It checks exact membership, storage ranking and index reuse across 1,000 updates. The thumbnail workload generates a 3,200 × 2,000 project and compares its first lookup with 20 cached reads. Record the build profile and avoid comparing debug and release timings.

On Mac run `cargo test --locked --bin myimage -- --ignored calico_foreground_uses_on_device_vision` with access to Apple Vision. The fixture uses bundled artwork. The regular suite also checks transparent fills, retained pixels, delayed steps, restoring two deletion batches out of order, storage confirmation, empty or missing rules, two-axis seam corrections and excerpts spanning video cuts.

The album benchmark compares a full archive rewrite to changing the title on a 256-capture album. On APFS the temporary copy can share original blocks. Other volumes may need space for another full album. No extra copy is retained on success.

The scroll benchmark begins after overlap detection. It adds 30 strips and checks the 12,000 × 2,000 result. The strip byte count excludes the viewport, final output, allocator overhead and GPU memory. The Library timer includes seven cached filters and excludes initial indexing, thumbnail loading and drawing.

### Bediz 6.0 local measurements

This Apple Silicon run used synthetic files and the Cargo test profile. Other builds were active, especially during the redraw test. Use the figures to choose which operations to profile again on an idle machine. They do not set speed targets for the installed app.

| Workload | Observation |
|---|---|
| 50,000 indexed files | Smart Album query 10.0 ms, storage breakdown and ranking 3.4 ms, seven cached searches 53.1 ms total |
| 10,000 projects and 100 favorites | Library redraw 28.5 ms with recount, 12.8 ms with cached counts |
| 256 captures, 39.5 MB album | Title update 18.3 ms, full rewrite 134.6 ms |
| 3,200 × 2,000 project | First thumbnail 1.95 s, cached average 9.2 ms over 20 reads |
| 30 extra strips at 320 pixels each | Growth 527 ms, assembly 468 ms, 96 MB of retained strip pixels |

First-time image processing and recounts take much longer than warm browsing. Measure those separately when changing the cache. Real capture latency, operating system graphics allocations and video synchronization require the desktop checks below.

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

## Compare builds with the offline runner

Use the same idle computer, test profile and run count for both revisions. Run the first command before switching revisions and the second one after switching. The script builds the test executable from the local Cargo cache. Use `--binary PATH` for an existing matching test executable.

```sh
python3 scripts/benchmarks.py before.json
python3 scripts/benchmarks.py after.json --baseline before.json
```

The runner records individual samples and their medians over three runs by default. On macOS it also reads the peak resident memory of each test process from `/usr/bin/time -l`, which needs access to process counters. A median above 135% of baseline time or 120% of baseline peak memory calls for investigation. The scroll workload must keep strip storage at or below 96,000,000 bytes. Check outliers again before drawing conclusions.

### Build 287 and 288 comparison

Three runs on the same Apple silicon Mac using the Cargo test profile gave the following medians. Memory figures include the test process and its fixtures. Use the desktop checks above to measure the installed app and graphics allocations.

| Workload | 287 time | 288 time | 287 peak | 288 peak |
| --- | ---: | ---: | ---: | ---: |
| Album title update | 11.42 ms | 11.71 ms | 23.27 MiB | 23.31 MiB |
| Cached thumbnail | 4.61 ms | 4.60 ms | 80.80 MiB | 80.83 MiB |
| Library redraw with cached counts | 0.61 ms | 0.62 ms | 27.09 MiB | 27.27 MiB |
| Smart Album filtering | 5.61 ms | 5.59 ms | 23.45 MiB | 24.00 MiB |
| Scroll assembly | 212.13 ms | 212.08 ms | 235.31 MiB | 235.36 MiB |

Both builds retained 96,000,000 strip bytes. All five workloads stayed inside the comparison thresholds.
