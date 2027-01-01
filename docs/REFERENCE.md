# Bediz reference and release archive

This reference preserves the detailed instructions and testing notes through 6.0. Some menus, shortcuts and platform limitations reflect earlier versions. See the [current overview](../README.md), [tutorials](https://bediz.gokcol.online/help/) and [latest downloads](https://bediz.gokcol.online/download/) for the current version.

Capture screenshots, record video, and annotate images or paused video frames on **macOS 14 or later and Windows**. Bediz is a native Rust app built with egui, winit, and wgpu.

[Download Bediz for Mac and Windows](https://github.com/gokcol/Bediz/releases/latest). Downloads include a Developer ID signed and notarized DMG or ZIP for Mac Apple Silicon and a Setup installer or portable ZIP for Windows x64.

[Get Bediz from Microsoft Store](https://apps.microsoft.com/detail/9PL3HWB23J38). Record a display or up to four windows in one MP4, then play it back and annotate individual frames in Bediz.

## About and updates

Open the Calico app menu or the **Bediz** menu on Mac. **About Bediz** lets you copy your version and build, see your edition and open its feedback page. **What’s New** includes recent versions offline. **Check for Updates…** uses GitHub for direct downloads on Mac and Windows, including portable copies, and Microsoft Store for Store installations on Windows. The Mac App Store edition offers **Open Mac App Store**. Optional daily checks are off by default. An indicator in the Calico menu shows new notes or an available update.

See the [shared desktop app standard](APP-EXPERIENCE-STANDARD.md) for the six apps.

## New in Bediz 6.0

- **Smart albums** in Library and Albums save a set of rules for file type, name, capture date, size and favorites. Save and view opens a live Library collection. Matching files stay in their original folders.
- **Library → Storage** shows indexed sizes by category. Review the 12 largest items, reveal one in its folder or confirm a move to Trash.
- **Library → Recently deleted** restores complete batches to their original locations without overwriting other files. The quick Undo still lasts 20 seconds. During this session, Bediz can also keep up to 50 previous files in whole batches. Use the system Trash or Recycle Bin after quitting.
- **Fill → Remove background** makes an editable transparent fill. Use Match edges on a graphic or Keep subject on a Mac for a photo. Select a smaller area first to limit the change.
- **Step Recorder** offers Manual and On click modes. Add step captures a screen without a marker. A delay of up to three seconds lets the screen settle.
- **Scroll Capture → Review joins before saving** lets you inspect seams, trim repeated rows and columns, undo trims and compare the result. Unchecked by default. Use a new capture if pixels were missed.
- **Video** lets you keep or export a marked range across cuts. Mac also offers repeat and clip reordering in Range and clip actions. On Windows, use Range to export an individual clip or undo a clip edit.

See [performance and stability checks](PERFORMANCE.md) for the repeatable workloads.

## New in Bediz 5.2

- **Library and Albums.** Filter by file type, resize thumbnails with the slider and choose how to group captures by day. Cards show dimensions and file size together. Hover over a thumbnail to see the original and modified times when available.
- **Return to your place on Mac.** Click the Bediz Dock icon to return to the same view, selection and scroll position.
- **Large albums and libraries.** Album saves check for conflicting changes and reuse unchanged records on Mac volumes with file cloning. The file format is unchanged. Library searches reuse their ordering and calendar, and extending a keyboard range updates just the changed items.
- **Capture across displays.** Any display prepares monitors in parallel and identifies when only some displays are available. Selecting a specific monitor prevents the shortcut from silently switching to another display.
- **Scroll capture.** Long horizontal and automatic vertical captures keep newly exposed strips and assemble the final image on a background worker. Panorama reuses space as the image grows.
- **Video editing.** The editor checks the 128 MiB project limit before accepting changes. The limit applies to the editable project, including embedded images. It does not limit the source recording or exported movie.
- **Windows Quick Preview.** For edits longer than ten seconds, choose **Quick Preview · 10 s** near the playhead or **Full Preview** for the complete timeline. **Export MP4** always exports the entire edit.
- **Mac presenter camera.** If the camera stops delivering frames during recording, Bediz flags the interruption and keeps recording the screen. When frames resume the presenter reappears.

## New in Bediz 5.1

- **Edit curved arrows.** Arrowheads, circles and diamonds stay attached through tight bends. Switch to an elbow and the bend handle stays on the line.
- **Organize captures from Recents.** Right-click a thumbnail to move an image to an existing album or create one in the picker. Review the move before confirming.
- **Customize any toolbar.** Open **More tools → Toolbar options** to switch layouts or choose tools. Drag the **More tools** button to move a Magnetic or Floating Dock.
- **Search and browse faster.** Bediz reuses small previews and recognized text during your session. Clear the search index in **Settings → Library**.

## New in Bediz 5.0

- **Record a walkthrough.** Choose **Step Recorder** from Home or Capture. Choose a display, close private windows and start the three-second countdown. Each primary click on that display saves a full screenshot to a local Walkthrough album. Pause with the capture shortcut or the floating controls. Choose **Done** to review editable markers, add captions and export a PDF. Check for missed rapid clicks and sensitive information before sharing.
- **Find captures by their contents.** Choose the magnifying glass in Library, Albums or an open album. Search visible text in Library projects or album entries with local OCR. Review highlighted matches beside thumbnails, or switch to a compact list. Sort results by date, name, folder or album without rescanning. Compare duplicate and similar captures side by side. Opening a match does not delete anything.
- **Reuse artwork.** Save up to 24 styles with the star in Editor. Drag a picture or a project's visible image from Recents onto the canvas as a new layer. Color palettes share recent colors for the session.
- **Set up the canvas.** In **Settings → Tools**, toggle automatic expansion, pick a preview color for transparency and assign letters to tools. The backdrop leaves exported transparency intact.
- **Find a command** with **Command+K** on Mac or **Ctrl+K** on Windows. Search for a tool while editing or choose Save As for email, presentation, PDF and web presets.

## Bediz 4.5

- **Four editor toolbars.** Magnetic Dock starts on the left. Drag **More tools** to another edge. Choose Floating Dock, Focus Dock or Classic in **More tools → Toolbar options** or **Calico → Settings → Workspace**. Your pinned tools keep their order.
- **Mixed text formatting.** Highlight a few words in a text box or callout to change just their typeface, size, color or emphasis. Projects saved with mixed formatting require build 231 or later.
- **Faster tool switching.** Click an active tool again to return to Select. Click the highlighted stamp to stop placing copies. Use **Command+Shift+A** on Mac or **Ctrl+Shift+A** on Windows to select all annotations.

## Edit and organize captures

Open **Home** to start a capture, record video or create an image from a template. In **Editor**, add editable arrows, shapes, stamps, steps, callouts, highlights and freehand ink. Use **Library** to browse projects or **Albums** to group related captures.

Bediz automatically creates and saves **`.myimage` projects**, keeping each original image and its editable changes together in one portable file. Browse images, videos and Step Recorder walkthroughs in **Library** and find recent projects, videos and albums in **Recents**. Switching images or quitting flushes pending edits; opening a project keeps its place until you change it. Existing capture/project pairs are matched by their original pixels, and verified old captures in MyImage’s dated storage are moved to Trash. External imported originals stay untouched. Deleting a project also trashes any remaining managed legacy image associated with it. **Save As…** saves an editable `.myimage` project or a flattened JPG, PNG, GIF, HEIF, TIFF, WebP or PDF copy with visible annotations included. Image edits are stored as reversible settings in the project.

Real capture, rounded PNG saving/viewing, and both physical capture shortcuts were verified on macOS in the capture milestone. Annotation and library milestones include automated tests and native macOS browsing, save/reopen, and editing checks. The export, image-edit, privacy, markup, freehand, grouping, layout, layers, clipboard, and 0.13.0 preset milestones add independent image/PDF checks and native macOS editing, export, and project-reopening checks. Results are recorded in [the validation record](RELEASE-VALIDATION.md). Windows runtime validation remains pending.

## Pick windows for video capture

In **Record video**, choose **Window** or **2–4 windows**. The picker shows
thumbnails and window titles. Type in the filter to find a window, then select
its thumbnail. Choose **Use window** to return to the recording controls.

Select two to four windows and choose **Arrange windows** to preview them side
by side, stacked, or in a grid. Set Fit or Fill, source detail, and pointer
visibility for each window. Adjust the split for two windows or reorder any
of the windows to change the composition. Choose
**Change windows** to reopen the picker or **Refresh previews** to refresh the
selected snapshots. **Record** saves all selected windows in one MP4.

In **Recording options**, set **Frame rate** to 15, 30, 60 or 120 fps, or
enter a custom value from 1 to 240 fps. The rate applies to the whole MP4.
Bediz falls back to 30 fps for invalid values or when the encoder rejects a
chosen rate at startup.

## Bediz 3.1 · build 127

Capturing keeps existing Recents thumbnails visible while only the new capture loads. Temporary capture hiding and clipboard retries preserve the cached previews. Intentional backgrounding still releases caches, and thumbnail storage remains bounded.

Paste text onto an open canvas with **Command+V / Ctrl+V** to create an editable text box. It uses the remembered Text tool appearance, preserves line breaks, supports undo, and remains editable in saved projects. Double-click to edit or drag to move. Pasted images remain independent, movable and resizable layers; image pixels take priority when a clipboard also includes URL text. Focused text fields keep normal paste behavior.

See [build 127 validation and release status](RELEASE-127.md).

## Retained from Bediz 3.1 · build 125

After a bucket fill, choosing another quick color, transparency or opacity now applies to the **next fill**. Completed areas keep their colors. To change an existing fill, select it with **Select** or **Layers**; the inspector says **Selected fill**, and recoloring and **Update fill region** remain available. Undo/redo and editable projects retain each fill independently.

See [build 125 validation and release status](RELEASE-125.md).

## Retained from Bediz 3.1 · build 124

SkyImage is now **Bediz** on Mac and Windows. The app, native menus, About, installers and Store listing share the new name; About retains both previous names. The Mac installer migrates a verified MyImage.app or SkyImage.app to Bediz.app, with rollback protection. Windows upgrades replace the old shortcuts with Bediz shortcuts. Projects, settings, permissions and update channels keep their existing identities. Download filenames and the GitHub repository path retain MyImage so older update clients continue to work.

See [Bediz release and migration details](BEDIZ.md).

## Retained from SkyImage 3.1 · build 123

Window scrolling now starts reliably after selecting a window. It also captures independently scrolling side-by-side panes: select **Window**, choose **Scroll Capture → Manual → Vertical → Start manual capture**, scroll each pane down in turn, then choose **Done**. Each pane retains its original column and separate history. Fixed headers and footers appear once, with neutral space beneath shorter captures. The preview shows how many panes were detected. Vertically stacked or overlapping scrolling areas are not supported by this version. See [build 123 validation](RELEASE-123.md).

The opaque Mac editor title bar and smooth transparent capture overlays from build 121 are retained.

Capture controls are compact, with icons, tooltips and a clear output percentage. **Region remains the default.** Select a region or window, then choose **Capture** for a still image or the secondary **Scrolling capture** icon for a longer image. Select Auto or Manual, press Start and choose **Done** when the preview is complete. The small mode menu stays available, and scrolling preserves your Region or Window preference. A live preview grows as sections are collected; Pause, Restart and Cancel stay close to the selection. Escape cancels capture, including when a capture menu is open. The default output size remains **100%**.

## SkyImage 3.0.1 · build 117

**Output size** offers 100% (Original), 75%, 50% and 25% in Capture Now and the selection toolbar. The selection stays full resolution. After capture, the completed image is resized once before reaching the editor, Library or clipboard. Original is the default; the chosen setting is remembered. At 50%, each dimension is halved and the image has one quarter of the pixels.

Click the **hotkey** in Capture Now to choose modifiers and a key. An unavailable shortcut leaves the previous binding active. **Quick Start & Hotkeys** and the shortcut editor have an X button and can be dismissed with Escape.

Mac capture removes the fixed 250 ms waiting period while preserving the smooth, undimmed startup confirmed in build 116. The menu-bar/Dock selection behavior remains in place. See [capture validation](CAPTURE-OVERLAY.md).

## SkyImage 3.0.1 · build 113 (Mac)

Capture overlays prepare while hidden and gently dim the screen over 160 ms, while accepting the first click and drag immediately. Mac overlays sit above the menu bar and Dock. Region drags survive transient pointer exits, recover missed mouse releases, and stop safely on focus loss. See [capture overlay validation](CAPTURE-OVERLAY.md).

## SkyImage 3.0.1 · build 111 (Mac)

Capture shortcuts and completed captures now wake the app directly, addressing capture that appeared only after clicking SkyImage. Background shortcut activation was confirmed on the installed, notarized Mac build. See [capture wake-up validation](CAPTURE-WAKEUP.md).

## SkyImage 3.0.1 · build 110 (Mac)

The Mac app is now **SkyImage.app**, including its Dock, native menu, About and capture windows. About says **Previously MyImage**. Its bundle identifier, signing identity, project format, settings and GitHub update channel are preserved. The local installer migrates a verified MyImage.app installation to SkyImage.app with rollback protection. Download filenames retain MyImage for compatibility with older update clients.

## MyImage / SkyImage 3.0.1 · build 109

Windows is now **SkyImage (previously MyImage)**, with matching app, About, tray, capture and installer labels. Existing projects, settings and Store updates are preserved. macOS retains **MyImage**. Signed, notarized Mac downloads and Windows installer/portable downloads are available in the release above.

## MyImage v3.0 · build 108

Build 108 fixes light backgrounds left in the dark Graphite Night finish: the Shapes and Stamps pickers, callout and magnify shapes and the in-place text bar.

## MyImage v3.0 · build 107

Build 107 merges the two top rows into one toolbar, adds the dark Graphite Night finish, opens images and projects dropped on the window, gives an empty editor Open, Capture and Paste actions, and themes the Capture view and capture overlay to match Capture Now. Segmented controls step with the arrow keys.

## MyImage v3.0 · build 106

Build 106 redesigns Capture Now: it is about a third smaller, has clearer mode tiles, sliding Send to and Delay controls, animated switches, the capture shortcut shown as keycaps, and four themes (Midnight, Ember, Aurora, Porcelain) chosen in Settings. Help for its controls appears in the panel header instead of popups. The Capture view, checkboxes and workspace chrome are refreshed to match.

## MyImage v3.0 · build 104

Version 3.0 brings the latest Mac and Windows changes into one release, including the centered About dialog, polished What’s New, and platform-specific update checks. The Windows Store package version is 3.0.0.0.

## New in 2.2.4 · build 103

What’s New now matches the About card with release highlights, a version badge, a dedicated update card, and always-visible action buttons.

The macOS top **MyImage** menu now opens the same centered **About MyImage** dialog as the bottom App menu. It also includes **What’s New** and **Check for Updates…**, and restores the editor when opened from the background.

## New in 2.2.3 · build 102

Build 102 added optional feedback links in About and What’s New.

## New in 2.2.2 · build 101

Build 101 introduced bundled release notes and optional background checks.

`release-notes.json` is the source for bundled notes and release copy. Run
`python3 scripts/release-notes.py github` or `python3 scripts/release-notes.py store`
to generate publication text. Keep its version/build fields aligned with Cargo,
Info.plist and the MSIX version; automated tests verify this.

## New in 2.2.1

Build 100 uses standard Microsoft Store app-data handling without the `unvirtualizedResources` capability. It includes the fixes through build 99: selection from canvas margins, steady canvas resizing, reliable macOS capture activation, clean Recents thumbnail bounds, and stable previews during Fill and other background edits.

Support: [orhan.gokcol@hotmail.com](mailto:orhan.gokcol@hotmail.com).

## New in 2.2

**Build 87:** Canvas resizing keeps artwork stable while dragging, with relative dimensions and placement controls. Open supported single-page `.snagx` projects as editable MyImage projects. The unified **Save As…** dialog saves projects or JPG, PNG, GIF, HEIF, TIFF, WebP and PDF copies; HEIF availability depends on native OS codecs.

**Build 86:** Capture starts on **Any display** by default. Move to either connected screen and select a region or window; in Full screen mode, click the screen you want. Fixed-display selection remains available. Each screen keeps its native capture resolution, and finishing or canceling restores the editor window.

A more compact ribbon and pinnable Styles panel leave more space for the image. Quick styles use three tabs of four previews, including four saved custom styles per tool. All tools can be reordered, including those in More tools.

New tools include **Style Brush**, **Measure**, a magnified **Color Inspector** with screen-wide picking, **Connected Arrows**, **Smart Erase / Repair**, **Edit Screenshot Text**, and **Redact for Sharing**. Text can follow horizontal, vertical, diagonal, circular, square or custom paths, with adjustable spacing, placement and path appearance.

Library supports drag selection, project checkboxes, filtered Select all/Deselect, and day checkboxes beneath year/month/day separators. Thumbnails no longer carry the PROJECT badge. Canvas context menus now have icons, repeatable 10% resize buttons, 25%/50%/125%/150% presets, an original-scale reset and a detailed resize shortcut (Command/Ctrl+Shift+R).

## Added in 2.1.2

Editing annotations keeps the main image stable: contained arrow gestures retain the original image texture, and project autosave preserves canvas brightness while edits are saved.

## Added in 2.1.1

This release added **Ctrl + Shift + C** on both platforms. See [Capture and view](#capture-and-view) for the current defaults.

Drawing tools remember their last-used styles and colors independently, including arrow endpoints, line patterns and text appearance, when switching tools, opening another image and restarting MyImage. Selecting existing artwork does not replace your drawing defaults.

## Interface and editing

Arrow and shape selections have a light, icon-only shortcut strip: color, vertical stroke-weight slider, line pattern, and either arrow endpoints or shape fill/outline. Popups use available space around the selection; advanced properties remain in the right inspector.

Open **Calico → Settings** in the bottom-right corner. Bediz opens **Library** when you’re browsing the Library or albums, **Capture** from the Capture or video start screen, and **Workspace** elsewhere. Switch tabs at any time. Changes apply immediately and persist.

- **Workspace** lets you choose the Editor toolbar, switch between Daylight, Night Studio and Linen, adjust interface size and pick Daylight colors.
- **Tools** offers Studio Color, Cobalt Duotone or Precision Outline icons and two pointer styles.
- **Capture** controls the Capture Now theme and whether Bediz starts at login.
- **Library** offers five browsing layouts and a confirmation before moving files to Trash.

**Settings → Tools → Pointer** offers Standard (default) and Calico. Calico includes a cat-accented arrow, open/closed grab paws, and matching crosshair, text, link, move, resize, status and zoom pointers. Precision hotspots stay exact. Fill keeps its bucket and selected color with a small cat accent. The same preference applies in the editor and capture controls. This UI artwork is excluded from image exports.

In any layout, open **More tools → Toolbar options**. Choose **Customize toolbar** to add or remove tools with the checkboxes and reorder them with the arrows. Removed tools stay available in **More tools**.

Switch toolbar styles in that menu or in **Settings → Workspace → Editor toolbar**. Your pinned tools and their order carry over.

Drag the **More tools** button to move **Magnetic Dock** or **Floating Dock**, or click it and use the arrow keys. Magnetic Dock snaps to a canvas edge. You can also pick a side in **Toolbar options**. Floating Dock stays where you drop it. **Reset position** restores just the current dock. **Focus Dock** hides while you work. Hover over or tap the bottom tab to bring the tools back. **Classic** restores the original toolbar for each theme.

Use the **Properties** icon on the editor toolbar to show or hide the right panel. The panel’s **X** closes it, and reopening brings back the selected section. Use the icons in the panel header to switch sections.

Drag the left divider of the right properties panel to resize it. Double-click the divider to restore its compact fitted width. With the divider focused, arrow keys resize it and Home resets it. Styles, Layers, Presets and Effects share the width during the session; the app starts with the compact fit.

Text and twelve callout styles edit directly on the canvas. The Magnify tool in **More tools** offers twenty visual presets with adjustable lenses and linked source areas. The Library sidebar and More/customization menus are more compact, and Fill has a dedicated pointer.

## Microsoft Store and signing

The macOS app and DMG are signed with Developer ID and notarized. The DMG contains
the same release app as the ZIP; drag it to Applications to install.
The GitHub Windows Setup installer and portable ZIP are **unsigned**, matching
MyPDF's direct-download approach. Windows may show an unknown publisher or
SmartScreen warning. Installation/update/removal are checked on a disposable
Windows runner; interactive capture, clipboard and device testing remain pending.
The installer is per-user, offers Open with integration without changing defaults,
and preserves projects/settings on uninstall.

We build Windows x64 releases in Parallels and use GitHub Actions for
independent checks. The [Windows release guide](../packaging/windows/README.md)
covers the local launcher, verification and packaging. Microsoft signs the
Store package after certification. See the
[Store preparation guide](../packaging/windows/msix/README.md) and
[privacy policy](../PRIVACY.md).

## Run

Install rustup (the repository pins Rust 1.100.1). On Mac, use Xcode 26 or later to build with the Speech framework. On Windows, install the Visual Studio C++ build tools and a Windows SDK.

```sh
cargo run
cargo run -- --background
```

`--background` starts with the window hidden after the menu-bar/system-tray icon is available. It does not install a login item or startup service.

**Calico → Settings → Capture → Start Bediz at login** is opt-in and off by default. It uses the macOS login-item service, the Microsoft Store startup task, or the current-user Windows startup entry. The operating system supplies the displayed status. Opening Settings or installing an update never enables it.

Startup status refreshes automatically when you open the Capture tab, return from system settings or change the checkbox.

**Background** keeps Bediz running for capture. On macOS, click its Dock icon or open the app again from Finder to restore the editor. **Open Editor** in the menu-bar/system-tray menu also restores it, including after using Capture Now.

For a local macOS app bundle:

```sh
cargo run -p xtask -- bundle
cargo run -p xtask -- bundle --debug # isolated output in target/bundle/debug/
open target/bundle/Bediz.app
```

Bundles use optimized release builds by default; `--release` is also accepted explicitly. `--debug` keeps development builds available. The bundle has a stable location at `target/bundle/Bediz.app` and bundle identifier `com.myimage.app`. macOS packaging requires a persistent signing certificate, verifies the signature, then creates a ZIP alongside the app. Configure the certificate once using [the signing setup guide](../packaging/macos/SIGNING.md). Builds never silently fall back to ad-hoc signing; disposable development builds must explicitly pass `--ad-hoc`. Distribution signing and notarization remain separate release work. On Windows, the same helper produces `target/bundle/Bediz.exe`.

Install the macOS release at `/Applications/Bediz.app`. Open that copy for everyday use. Settings, captures, projects and annotation assets remain in their existing folders.

Home is the initial workspace and sits immediately before Editor. It provides the calico Open image, Capture, Paste image and Create chips plus Recents. Returning Home keeps the current document and its edits; Continue editing returns to that image. Opening another image still uses the normal unsaved-changes protection.

Open the bottom-right Calico menu and choose **Settings → Workspace → Interface size**. Choose Small (90%), Normal (100%), Medium (107.5%), Large (115%), or Very Large (130%). Medium is the default for new settings. The choice applies immediately and persists across launches. Interface labels and controls scale together, independently of image pixels, exported dimensions, annotation text, and canvas pinch zoom.

The calico screen-capture cat is bundled as the macOS Applications/Finder icon and the running app's Dock/window icon. The original transparent artwork and generated icon assets are in `assets/branding`; `cargo run -p xtask -- icons` regenerates the assets on macOS.

Recents, Library and Open share a background image loader. It decodes and prepares GPU-ready pixels off the UI thread, including the initial composition of editable effects. A 128 MiB / four-file CPU cache reuses recently opened originals and display pixels, checks file metadata before reuse, and releases its entries when the app is hidden to the menu bar/tray. A separate 64 MiB / three-image GPU texture cache avoids re-uploading the same version-checked source on warm opens; it is also cleared when the app is hidden. Original resolution and editable annotations are retained. Thumbnail uploads are spread across frames to keep browsing responsive. With the bottom strip open, a separate worker prepares the next project in the current browsing direction. It keeps one speculative job, retains the active file within the existing cache budget, rechecks file versions before reuse and discards stale or cancelled results when the window is hidden. Oversized projects use the normal explicit-open path. Switching through an unchanged strip avoids rewriting settings, and the canvas dissolve lasts 80 ms.

## Autosave and crash recovery

Unfinished images and projects are automatically saved to a **separate editable recovery copy**, about five seconds after changes, once a canvas gesture is complete. Encoding and disk writes run in the background. The status bar shows **Autosaved** or an actionable warning if recovery storage is unavailable. Autosave never overwrites the source image or your manually saved project, and exporting a flattened image does not clear the editable recovery copy.

On the next launch, **Pick up where you left off** lists unfinished work with its name and autosave time. Choose **Recover** to open its original pixels, image edits and annotations for editing, **Discard recovery** to remove only that temporary copy, or **Decide later** and return through **App menu → Recover unfinished work**. A recovered document requires Save project / Save As to choose a permanent file; recovery does not silently overwrite its original. Undo history before the exit is not restored. Edits since the last completed autosave may be missing.

A successful project save, returning to the clean state with Undo, or explicitly discarding changes clears the current recovery copy. A normal quit retains any older recovery copies you deferred. Closing to the menu bar/tray keeps unfinished work protected. Each running instance locks its own draft, and only one latest snapshot is kept per unfinished session. The recovery folder is local application data (`Library/Application Support/com.MyImage.MyImage/Recovery` on macOS), separate from the configurable capture/project library, so moving your library does not remove recovery data. Demo runs use a separate temporary recovery folder.

## Build storage

Development and test builds disable incremental compilation and keep only file/line debug information for workspace code; dependency debug information is disabled. These settings apply to macOS and Windows builds. Compiled dependencies are still cached, but the large incremental caches and full dependency debug metadata no longer accumulate by default. Rebuilding changed code takes longer. Release optimization and signing settings are unchanged.

Every successful `cargo run -p xtask -- bundle` (release by default) automatically preserves the previous package in `backups/`, then cleans known macOS/Windows debug and release caches and obsolete QA app copies. It retains one rollback per platform/architecture, the new package in `target/bundle/`, small review screenshots, source snapshots and editable projects. New backups use `MyImage-rollback-macos-<arch>.zip` or `MyImage-rollback-windows-<arch>.exe`; copied bytes are verified before older backups are pruned. Repackaging the same numbered Mac release (or identical Windows executable) preserves the existing rollback. The very first release has no prior package to retain.

Failed builds/signing/packaging do not trigger cleanup. A failed backup stops cleanup, keeps existing backups, and preserves the previous package in staging with its location printed. A release lock prevents overlapping release jobs; active Cargo builds, running QA apps, linked folders, unrecognized paths and paths containing projects/user media are skipped. Skips are printed and retried after the next release. Cleanup never installs, quits or modifies `/Applications/Bediz.app`, and never visits your capture/project folders or signing credentials. A small running build-helper executable and empty Cargo lock directories can remain, particularly on Windows.

`--debug` packages go to `target/bundle/debug/` and do not trigger cleanup or replace the release package. Plain `cargo build --release` only compiles; use `xtask bundle` for the release-and-cleanup workflow. Complete dependency caches are removed after releases, so the next development/release build is a cold build.

`cargo clean` removes the entire `target/` tree, including packaged build outputs and review evidence. It does not remove `backups/`, the installed `/Applications/Bediz.app`, or the image library. Avoid cleaning while a build or a QA app from that directory is running.

## Capture and view

Capture home has visual **Region**, **Multi-region**, **Window**, **Full screen**, and **Text** cards, a display selector, **Off / 3s / 5s / 10s** timer chips, an **Include pointer** toggle, and a prominent **Capture Now** panel. Each new region starts as a rectangle. Settings persist between launches.

Open **Capture Now** from the menu bar or system tray. Press **Ctrl + Shift + C** on macOS or Windows to start capture directly. Click the menu-bar/tray icon to open the 560 × 292 Pearl Compact panel: a shared mode selector above display, Editor/Clipboard destination, pointer, capture-on-release and delay controls grouped on the left, with a large red circular Capture button on the right. Its lighter graphite shell and violet controls match the Pearl Compact design independently of the editor theme. Escape or clicking outside dismisses the panel. **Open Editor**, **Library**, and the **More settings** icon provide direct navigation. Right-click retains the native menu; keyboard capture shortcuts still start capture directly. **Keep ready in background** hides the app while these entry points remain available. The **File** menu at the far right of the workspace toolbar contains **Open…**, **Open Project…**, **Save Project**, **Save As…**, and **Print…**.

Choose **After capture → Editor / Clipboard** in Capture settings, or use the destination icon menu in the capture toolbar. **Clipboard** copies pixels at the selected output size (100% by default) for pasting into another app, saves a PNG in Library, and closes the capture overlay without opening or replacing the Editor. Your existing document, unsaved edits and undo history stay intact. This also works for full-screen, window and scrolling captures; scrolling finishes with **Done**. The destination is remembered for later captures and hotkeys. Completion appears in Bediz's status bar and tray tooltip; clipboard failure retains the image and offers **Retry copy** or **Open capture in Editor**. The Editor destination asks about unsaved work before replacing it with the completed capture.

1. Select a capture type and adjust its options. Capture Now hides Bediz before taking the screenshot.
2. **Region:** click a highlighted window or drag a rectangle on the frozen screen, drag inside to move it or drag an edge/corner to resize it, then click **Capture** or press Enter. The magnifier shows original pixels at a consistent **4×** zoom, with pixel coordinates, while placing or adjusting the boundary. It waits for a fresh pointer event after the overlay opens and pads screen edges instead of stretching them. The toolbar looks for free space around the selection. Drag its dotted handle to move it for this capture, or double-click the handle to restore automatic placement. **Reset** lets you redraw and **Esc** cancels.
3. **Window:** point to a window to highlight it, click to select, then Capture/Enter. Space switches Region/Window inside the overlay; Tab cycles overlapping window candidates. Confirmation controls move near the completed selection. The native backend captures that window; closed/unavailable windows report an error. **Full screen** saves the chosen display directly after the selected delay.
4. **Scroll Capture** works with a single rectangular region or window. Open it beside **Capture** and press **Start** when ready. Your original selection mode stays unchanged.
   - **Auto** starts with **Down** and the speed from Settings, **Balanced** by default. Choose Up, Right or Left for other directions. Precise gives pages more time to settle. Fast scrolls one way. All speeds keep the original resolution. Automatic input is available on Windows and in the direct-download Mac app.
   - **Manual** lets you choose **Vertical** or **Horizontal**. Press **Start manual capture** and scroll down or pan sideways with your mouse or trackpad. Keep half the previous view visible, hold the zoom steady and use continuous scrolling for PDFs.
   - For a rectangular region, choose **Single direction** for a long page or wide table. Choose **Panorama** to capture across and down. Start at the top left, include useful labels and leave scrollbars and the ribbon outside. Choose **Start panorama**. In Auto, Bediz scrolls for you at Balanced or Precise speed. In Manual, follow the arrow in small steps.
   - Choose **Set right edge** when the last column you want is visible. Bediz locks that width and alternates across the sheet as you move down. Choose **Finish** at the last row. Auto completes the last pass for you. In Manual, follow the arrow across the remaining cells until Bediz saves the image.
   - **Mark visually** lets you draw around the scrolling content. Adjust the shaded areas to keep headers and footers for vertical capture, side columns for horizontal capture, or frozen rows and columns on all four sides for Panorama. Choose **Apply** to include each shaded area once. Uncheck the option to ignore the marks or choose **Fine-tune** to adjust them in pixels. **Esc** discards changes to the guides and returns to setup.
   - The compact bar leaves the live preview visible on Mac and Windows. Choose **Pause** to switch from Auto to Manual or **Restart** from the current view. **Resume** stays in the same spot. Choose **Done** to keep the result or **×** to cancel. If only the first view was captured, choose **Keep visible area** to save it.
5. Captures save as PNG in the dated library and go to the chosen destination: Editor or Clipboard. Include pointer uses the native cursor with its hotspot; turn it off for clean screenshots. Scrolling capture omits the pointer to keep it out of stitched content. Scrolling captures are bounded to 32,768 pixels per side and 100 megapixels.

Bediz registers one capture shortcut. On macOS, it resolves the typing key from the keyboard layout active at startup. Finder can use Command + Shift + . to show or hide hidden files. Capture starts as soon as you press the shortcut. Holding it down starts only one capture. Release the key to use it again.

The chosen display is used for shortcut captures, independently of the mouse position. If it is unavailable when displays are refreshed, Bediz selects the primary display or the first available display. Use **Refresh displays** after changing your monitor setup.

**Open…** reads PNG, JPEG, WebP, BMP, TIFF, GIF, and `.myimage` projects. Imported images can be annotated; existing text or shapes already flattened into their pixels cannot be separated into editable objects. Animated files currently open as a still image.

Captures default to the user's Pictures folder under `MyImage`, with paths shaped like:

```text
MyImage/YYYY/MM/DD/HHMMSS-nanoseconds.png
```

Dates use the computer's local time. A completed PNG is published without overwriting an existing capture. If saving fails, the image stays in memory and **Retry saving capture** is available in View only; choose a writable folder in Capture first.

**Capture immediately after selection** in Capture options is off by default. Turn it on to capture a region on mouse release or a window on click. Hold Shift as you release a region to edit the shape before capturing. With immediate capture off, adjust the boundary and choose Capture as before.

**Shape** appears on the floating toolbar after you draw a region. Choose **Ellipse** and Shift-drag a corner for a circle. Use **Four corners** to adjust each corner and **Align** to straighten an edge. For **Lasso**, trace inside the box and release to close the outline. The pixels outside the shape become transparent. Choose **Rectangle** to recover the original box. Scroll Capture is available only for a single rectangular region or a window.

**Multi-region** combines up to 32 regions into one PNG, preserving their screen positions with transparent gaps. Each region has its own Shape choice. Drag in an empty area to add a rectangle; drag a region or its handles to move/resize it. Hold **Command** on Mac or **Ctrl** on Windows while starting a drag to add an overlapping region, or enter Multi-region directly from Region mode. **Remove** or **Delete/Backspace** removes the selected region; **Reset** clears all. Finish with **Capture** or **Enter** (even when immediate capture is enabled). Editor and Clipboard destinations both support the transparent result.

## Browse the library

**Ctrl-click** (also **Command-click** on Mac) toggles multiple thumbnails in Library or Recents. **Shift-click** extends a range. In Recents, Library and an album’s **Browse by date** view, **Shift+Left/Right** extends the selection by one thumbnail. In Library and **Browse by date**, **Shift+Up/Down** moves the end of the selection by one row, skipping date headings. If a row is short, Bediz selects through its last thumbnail and returns to your column on the next full row. Reverse direction to shrink the range or press **Esc** to clear it. The open file stays in place.

**Ctrl/Command+A** selects the visible collection while a thumbnail has focus. Selection borders and counts are separate from the small dot marking the open image in Recents. **Delete/Backspace** and **Move to Trash…** ask for confirmation by default. To restore that prompt, turn on **Settings → Library → Ask before moving files to Trash**. The system Trash or Recycle Bin provides recovery. Search fields retain ordinary text-editing shortcuts.

Right-click a thumbnail for **Open in Editor**, **Copy**, **Rename**, **Duplicate**, **Favorites**, **File info**, and **Reveal in Finder/Explorer**. **Copy** puts one saved image on the system clipboard at full resolution, including transparency and the saved annotations/effects of `.myimage` projects. It runs in the background, confirms **Copied to clipboard**, and keeps the open document and Recents order unchanged. A selected batch stays selected when right-clicked; Copy is available for a single file. Duplicating a `.myimage` file retains its original and editable objects; renaming preserves its extension and never replaces another file. Recents also offers **Reveal in Library** for files inside the library folder and **Remove from Recents**, which hides entries without deleting files. Reopening a hidden file adds it back.

1. Choose **Library** in the top toolbar. It browses the same folder used for new captures, including images and `.myimage` projects in its subfolders.
2. Under **Collections**, choose **All files**, **Images** (including editable projects), **Videos** (MP4 and MOV), **Step Captures**, or **Favorites**. Each Step Recorder walkthrough appears once. Double-click it to review all its steps. Other albums stay in **Albums**. Select a year, month or day, or search within a collection. The date counts follow the collection, and Back and Forward restore earlier views.
3. Sort by **Date modified**, **Date created**, **Name** or **Size**. Click the active sort again (or its direction arrow) to reverse the order. Drag the slider to set a preferred thumbnail width from 56 to 288 px. Bediz distributes extra space evenly across the columns so full rows reach both edges. The buttons at each end adjust the preferred width by 16 px. With the slider focused, the arrow keys adjust it by 1 px.
4. Double-click a thumbnail or choose **Open in Editor**. Project annotations stay editable. Hover a card to star it, or use its right-click menu. Favorites and display preferences are remembered.
5. Use **Refresh library** after changing files outside Bediz. Returning to Library and successfully saving a capture, project, or export also refreshes the listing. **Folder** selects the library and destination for future captures.

In **Settings → Library → Date groups**, choose **Framed days** (the default), **Slim bands** or **Date rail**. These styles apply to Gallery Cards, Classic and an album’s **Browse by date** view. Click a date heading to fold or unfold a day. Its checkbox selects or deselects the entire day, including items outside the viewport. Shift ranges skip folded days.

Project thumbnails include saved image edits and annotations. Browsing does not discard the image currently open in the editor; opening a different item prompts to save unsaved changes. Save projects beside their source captures to find both in the same dated folder.

Valid `YYYY/MM/DD` folders determine an item's date, so saving edits does not move a capture to another day. Files outside that structure use their last-modified date in the computer's local time. Choosing a different **Library folder** also changes where future captures are saved; existing files are not moved. Projects saved outside the selected library folder are accessible through **Open…** or by choosing their containing folder.

Scanning and thumbnail decoding happen in the background. Only visible thumbnails are requested, and the in-memory thumbnail cache is bounded. Symbolic links and hidden subfolders are skipped. Unreadable folders and failed previews show errors without preventing other captures from opening.

## Edit and save

Dialogs and prompts share the **Studio Contrast** design: charcoal headers, contextual icons, soft shadows and compact raised buttons. The same treatment covers export, image/canvas sizing, text, stamps, presets, library actions, storage, recovery and unsaved changes. Long content scrolls within the window and action rows wrap for larger UI text. File and folder pickers retain the native macOS/Windows interface.

Selected editable objects show a compact floating properties bar near their boundary and matching controls in the right inspector. Use swatches, visual style menus, presets and sliders. Arrows support solid/dashed/dotted lines and independent endpoint shapes/sizes. A slider drag creates one undo step; exact numeric entry remains optional. Arrangement stays in the inspector footer.

Choose **More tools → Toolbar options → Customize toolbar**. Extra tools remain in **More tools**. Open **Properties** to adjust the selected tool or object, manage layers and apply presets. Right-click the image for crop, resize, rotation, clipboard and zoom controls.

1. Capture an image or choose **File → Open…** to start in Editor. **Open Project…** opens editable `.myimage` and `.snagx` files.
2. Choose **Text** and click the image, or double-click an existing caption or callout. Drag across a phrase and use **Aa** to change its typeface, size, bold, italic or underline. Use the swatch to change the selected words’ color. With a caret and no highlighted text, these controls affect the whole box. Alignment applies to the whole box. Press Command/Ctrl+Enter to apply or Esc to cancel. Choose **Arrow** or **Shapes**, then drag on the image. **Shapes** opens a compact picker in the right inspector. **2D** contains rectangle, rounded rectangle, ellipse, triangle, diamond, pentagon, hexagon, star, cross, and parallelogram. **3D** contains cylinder, prism, cone, sphere, hexagonal prism, torus and tetrahedron, drawn as editable projected diagrams with internal edges. The torus keeps its center transparent. Quick styles preview the chosen shape; color, stroke, and fill remain adjustable. Selecting an existing shape lets you change its type without losing its bounds or style, with undo support.
3. Choose **Select** to move an annotation or drag its handles to resize it. The annotation list selects overlapping objects; **Raise** and **Lower** change their stacking order. The text handle scales text size, and double-clicking opens its text editor.
4. Use **Undo** / **Redo**, or Command/Ctrl+Z and Command/Ctrl+Shift+Z while the canvas has focus. Delete removes the selected object. Arrow keys nudge it one image pixel; Shift+arrow keys move ten pixels. Text fields keep their normal text-editing shortcuts.
5. Choose **Save project** (Command/Ctrl+S). The first save opens a native file dialog in the storage folder’s `Projects` subfolder (normally `~/Pictures/MyImage/Projects`). Existing projects keep their location when saved; Save as starts beside that project. Use **App menu → Storage folder…** or **Library → Storage** to see the current paths, open them in Finder/Explorer, or change storage for future captures and new projects. After choosing a new folder, keep **Move existing captures and projects** checked and choose **Move and switch** to migrate the current library. Uncheck it and choose **Use folder** for future files only. Migration preserves date subfolders, favorites and Recents, gives conflicting files unique names, and updates an open project’s save location without discarding its unsaved edits. Only supported images and `.myimage` projects inside the current library move; external Recents, linked folders and other file types stay in place. **Save As…** (Command/Ctrl+Shift+S) offers editable projects and image/PDF copies. Reopen it with **Open…** to continue editing.
6. Choose **Save As…** and an image or PDF format for a finished copy to share. Saving an image copy does not replace project saving or clear the unsaved-edit indicator. Unsaved edits prompt before opening another file, capturing again, or quitting. Closing to the tray keeps the current project in memory.

Projects use a versioned `.myimage` container with image-edit settings, annotation JSON, and an embedded lossless original PNG. Saves use version 30 only for mixed formatting within text boxes or callouts. A project with these edits requires a Bediz build that supports version 30. Other projects keep the format version required by their features. Earlier projects still open, with version 1 acquiring identity image settings. Coordinates and sizes are stored in original-image pixels. Save operations publish a complete file atomically. Projects travel without sidecar images; undo history is session-only. Text supports bundled and installed fonts, per-phrase formatting, and paragraph alignment. Unsupported glyphs may use font fallback.

Storage migration copies and verifies files on a worker, saves the new library/Recents references, and only then removes unchanged originals. Copy or preference-save failures keep the original library usable; any completed destination copies are retained and reported. Files changed externally before cleanup are retained at the source with a warning. Old empty directories can remain. Migration requires enough free space for verified copies and a separate destination outside the source tree; Windows runtime/cross-volume behavior is not yet natively tested.

Drawing tools stay active so you can add several objects in a row. Click the active tool again on the toolbar or under **More** to return to **Select**. For **Text** and **Callout**, this also finishes the current edit and keeps what you typed. Click an object to show its handles, floating controls and properties. Drag a box from the canvas or its margin to select pixels. Use the floating layer checklist to edit the visible image, the active layer, or checked layers.

Draw in the empty workspace or continue beyond any canvas edge to add transparent space automatically. Moving or resizing objects and groups, placing text, stamps or step markers, and duplicating annotations can also grow the canvas. The expansion previews while drawing and commits with the object as one undo step; Escape cancels a drag. Original pixels and all object layers remain editable.

Closed shapes have eight small white resize handles: corners resize both dimensions, while side midpoints adjust only width or height. Handles have dark outlines for visibility on light or dark artwork, with larger invisible hit targets for easy grabbing.

For arrows and lines, drag the center diamond to bend the line, then drag the yellow points directly on the curve or either endpoint. Each yellow point follows your pointer while the opposite yellow point and endpoints stay fixed. **Straighten** removes the bend. These curve points remain editable after saving, copying, grouping and reopening.

## More editor tools

- **Magic Wand:** click a color, set tolerance (0–100%) and optionally select matching colors everywhere. Click again to recalculate. Use Copy, Move pixels, Delete pixels, Blur, Pixelate or Fill on the selected pixels. The saved operation retains the exact pixel mask.
- **Magnify:** drag a lens, choose Oval or Rectangle, adjust 1–8× zoom, border color and thickness. Select it later to move, resize or change its properties.
- **Spotlight:** drag a focus area, then adjust surrounding dimming and blur independently. The focus region stays clear. Shape, bounds and strength remain editable.
- **Simplify:** draw opaque editable blocks over details, with a color palette and oval/rectangle choices. **Auto simplify** finds text-like rows using a contrast-based detector and creates separate editable blocks. Detection is a starting point; review the result and adjust or delete individual blocks.
- **Cut Out:** choose Horizontal or Vertical, drag a strip and click Apply cut out. The remaining sides join and the output dimensions shrink. Up to 16 strips are stored in original-image coordinates; overlapping strips are combined. **Restore** removes a cut at any time, including after reopening. Image resize is cleared when applying a new cut. Original pixels and annotations remain intact.

All effects participate in project saving, undo/redo, layers, thumbnails and image/PDF export. Cut outs are image geometry, managed in the Cut Out panel. The project keeps original pixels; share a flattened export when you want only the edited result.

## Templates and recent work

**Home → Create** offers a blank canvas, visual overview, two-, three- and four-step guides, before/after comparison, and a landscape walkthrough. Double-click any template to open it in Editor with the current settings. To customize it first, click once, adjust the title, then choose **Create image**. Blank canvases also offer dimensions and background color. Template titles, captions, and image placeholders are separate editable objects. Select a placeholder and choose **Replace image / SVG…** in the right panel. Imported artwork fits inside its bounds without stretching. Double-click captions to edit their text.

The collapsible **Recents** strip below Editor combines up to 24 recently used files with the newest captures from the library folder. It includes projects saved outside the library folder. Opening an existing thumbnail keeps the strip in place; completed edits, saves and new captures move the file to the front. Clicking another thumbnail with unsaved changes triggers the existing Save/Discard/Cancel prompt. Recents remembers file paths and their order, not separate unsaved editing sessions. Save a new template as a project to add it to the strip. **Refresh** updates external file changes.

Use the icons beside **Refresh** to filter Recents by **All**, **Images**, **Videos**, **Albums** or **Favorites**. Filters last for the session. Press **Esc** in the strip to clear the selection and keep the current file open. Switching filters also clears the selection and leaves the stored history intact. Hold **Space** over a thumbnail in Recents, Library or Albums for **Quick Peek**. Move the pointer across thumbnails to compare them. Videos show a still frame. Release Space to close the preview.

Deleting the active image or video opens the next visible image or video in the strip, falling back to the previous one. Click **Undo delete** in the status bar within 20 seconds to restore the last batch to its original folders. In Library, use **Command+Z** on Mac or **Ctrl+Z** on Windows. A file with the same name blocks restoration until you move it aside. The system Trash or Recycle Bin keeps its copy.

## Stamps and signatures

Choose **Stamps** in the main toolbar. The right panel has search and six categories: **Symbols**, **Stickers**, **Activity**, **Business**, **Smileys and People**, and **Signatures**. Symbols, Stickers, Activity, and Smileys and People each include 30 built-in stamps; Business includes 40 (160 total). Drag a preview onto the image to place it, **double-click** to insert at the image center, or single-click a preview and then click the image. Click the highlighted stamp again to stop placing copies, or click **Stamps** again with the gallery open to return to Select. The gallery uses five compact columns and scrolls independently above a fixed property shelf. **Size** and **Opacity** set the next insertion; selecting an existing stamp shows its displayed-pixel **W/H**, a **Link** toggle for proportions, and opacity. Replace artwork and Edit SVG stay beside these controls; **More** holds selection, grouping, layout and privacy actions. A drag preview shows the drop location; Escape or dropping outside the canvas cancels. Insertions are undoable and remain editable, including SVG and signature stamps. Use Select to move or resize it; opacity, layers, grouping, duplication, clipboard, presets and privacy filters remain available.

**Signatures → + Add → Import image / SVG…** adds a local image to your reusable signature collection. Transparent PNG preserves a clear background. Imports accept SVG, PNG, JPEG, WebP, TIFF, BMP and GIF (first frame). Raster images are normalized to PNG, bounded to 2048 pixels per side and 1 MiB encoded; SVG imports keep their source. Signatures holds up to 64 entries; all custom collections together are bounded to 16 MiB; projects allow up to 3 MiB of embedded stamp payloads within the existing metadata budget. Imported images are embedded in each project and copied with annotations, so reopening does not depend on the source file or signature collection. Signature artwork remains an image object with editable position, size and opacity, rather than editable handwriting paths.

Built-in artwork is [Twemoji v16.0.1](https://github.com/jdecked/twemoji/tree/v16.0.1), by Twitter and contributors, under CC BY 4.0. [Attribution](../assets/stamps/ATTRIBUTION.txt) and the [graphics license](../assets/stamps/LICENSE-GRAPHICS) ship with the source and packaged application.

Use **+ Add → New category…** to create your own collection, then **Import image / SVG…** or **Design SVG…** to add artwork. Up to 32 custom categories can hold 128 stamps each, within the shared collection size limit.

**Design SVG…** provides a description field, **Copy AI prompt**, an SVG source editor, and a transparent preview. Paste the prepared prompt into any AI service yourself, then paste its SVG response into Bediz. Choose **Preview SVG**, then **Save stamp**. Bediz does not call an AI service or require an API key. **Edit SVG source…** reopens the source and description; selecting an inserted stamp allows an undoable artwork update. Other inserted copies remain independent. SVG source travels inside projects, annotation clipboard data and presets.

SVG stamps must be self-contained static artwork, at most 256 KiB, using paths, shapes, text and local gradients/masks. Scripts, external resources, embedded images, CSS, filters and `use` elements are rejected. Rendering uses Rust's resvg with bundled fonts, not a browser. Source remains vector-editable; canvas/export rendering rasterizes at a bounded resolution of up to 2048 pixels per stamp. Raster-image replacement keeps an embedded normalized image; SVG replacement keeps the SVG source.


## Select areas and objects

Choose **Select** and drag from the image or its margin to select a rectangle. In **Properties**, choose **Ellipse** for an oval or **Lasso** for a freehand outline. Hold Shift while dragging an ellipse to make a circle.

For **Polygon**, click around the outline, then click the first point, double-click the last point or press Enter to finish. Backspace removes the last point. Escape cancels the outline.

The floating layer checklist defaults to **Visible image**. Choose **Active layer** or check individual layers to control which pixels you copy, move, rotate or clear. Projects that store shaped edits on individual objects require Bediz build 240 or later.

Dragging inside moves the selected pixels and leaves transparency behind. During a pixel move beyond any edge or corner, the moved pixels and transparent canvas extension appear live. The original image stays fixed at the current zoom while dragging; release commits the new canvas size. Moving back inside removes the temporary margin. The move and canvas expansion remain editable and Undo restores both together. Dragging an edge or corner adjusts only the selection boundary, without stretching the pixels. Choose **Adjust boundary** when you want interior drags to reposition just the selection for copying; **Move pixels** switches back. The panel also offers **Delete pixels**, **Blur**, **Pixelate** and **Fill**. Escape restores the previous selection during a drag; otherwise it deselects.

The Selection panel's **Width** and **Height** fields use the final copied-image pixels, including image crop, rotation and resize. Type a value or drag a field to adjust it. Copy uses the entered size immediately. **Lock aspect ratio** captures the current proportions and applies them to both fields and all boundary handles, with whole-pixel rounding. Enlarging near an image edge shifts the boundary inward when needed so the dimensions remain inside the canvas. These fields adjust the selection only, even when starting from a saved effect, and preserve lasso/color masks. Shift-dragging an ellipse locks its proportions. Other new selections, Select All and Deselect clear the lock.

Blur and Pixelate are also available when an object or group is selected, and cover its bounding region in the composed image. Strength remains adjustable. A shaped selection restricts filtering and deletion to its outline. Delete clears area pixels to transparency; Delete on an ordinary selected annotation removes that object.

Area moves and deletions are reversible operations in the layer stack. Moving samples the composition below the operation and clears its source; the original image and underlying annotations remain in the project. Later edits to lower layers are reflected in the moved content. Undo, layer visibility and **Remove edit** restore covered content. Area move/delete operations are tied to this image and cannot be copied into other images or saved as annotation presets. Regular shapes and annotations retain their existing copy/preset support.

## Fill backgrounds or make them transparent

Choose **Fill** in the main toolbar, pick a quick color or custom color, then click the background. The default fills connected, similar-colored pixels and stops at contrasting solid lines. Lower **Tolerance** protects edges; higher values include more color variation. **Global fill** also reaches disconnected matching regions. On a uniform canvas, one click fills the canvas. Select a region first to limit either mode to that area. The selection boundary stays visible while Fill is active.

Choose the checkerboard swatch or **Transparent fill** to clear the region's pixels. **Opacity** supports partial transparency. PNG, WebP and TIFF preserve alpha; JPEG and PDF use the export background setting.

Each fill is an editable layer in the `.myimage` project. Its color and opacity update immediately. **Update fill region** recalculates from the original-resolution composition below that fill, using its saved click position, selection and current tolerance/Global setting. Use it after changing underlying artwork as well. The saved region stays fixed until you update it, so preview scaling cannot cause a fill to leak through a thin line. Cropping, resizing and rotating the image retain the fill and original pixels. Hiding or removing the fill restores the content below it; undo/redo includes fills. Fills are image-specific and cannot be copied between images or stored as annotation presets.

Boundary calculation runs in the background. A fill can store up to 65,536 scanline runs, with 131,072 across a project; very fragmented fills report a limit and leave the document unchanged. Reduce tolerance or select a smaller area if needed.

## Multi-select, groups, and duplicates

- **Multi-select:** with **Select** or in the Layers panel, Shift-click annotations to add or remove them. Shift-drag from the empty workspace to select fully enclosed annotations. Use **Select all annotations** for all objects or **Select all [type]** in the inspector for matching objects. Command/Ctrl+A selects the whole image for copying.
- **Group:** choose **Group** or Command/Ctrl+G. Clicking a group selects its members together. Drag to move them, use arrow keys to nudge them, or drag a corner handle to resize them proportionally. Lower, Raise, and Delete apply to the selected objects together.
- **Edit one member:** Alt/Option-click an annotation or its member row in Layers to change its text, color, thickness, or other properties without ungrouping. **Ungroup** or Command/Ctrl+Shift+G separates the selected groups into individual annotations.
- **Duplicate:** choose **Duplicate** or Command/Ctrl+D to create an offset copy of the selection. Copied groups have independent identities, so editing or moving a copy does not change its source. Duplicating an individually selected group member creates an ungrouped copy.

Groups remain editable after saving and reopening a `.myimage` project. Grouping preserves layer order and appearance, including privacy effects. Groups are flat: grouping existing groups merges their members into one group. Undo/Redo covers grouping, duplication, and collective edits during the current session. Exports and thumbnails show the resulting composition without selection outlines.

## Alignment, distribution, and snapping

Select annotations, then use **Align & space** in the inspector:

- **Left / Center / Right** aligns horizontal edges or centers within the selection’s bounds.
- **Top / Middle / Bottom** aligns vertical edges or centers.
- **Space horizontally / Space vertically** creates equal gaps between at least three objects, keeping the first and last in place. When the objects do not fit, the equal gaps can be negative (overlap).

A fully selected group counts as one object, preserving its internal layout. Alt/Option-selected individual members can be arranged separately. Directions follow the displayed image, including crop, rotation, and output resize. Each arrangement is one undoable edit, and the new positions stay editable when saved in `.myimage`. Layer settings are saved alongside these editable positions.

**Snap to guides** is on by default. Drag a selected annotation or group near an edge or center. A short magenta line with dots connects the matching points on nearby objects. Guides for the canvas span the image. Drag between two neighbors in a row or column to see paired marks when the gaps are equal. Snapping works within six screen points at every zoom level. Hold **Option** on Mac or **Alt** on Windows during the drag to move freely, or turn off **Snap to guides**. Drawing, resizing and keyboard nudges stay precise. Guides disappear on release and never appear in projects, thumbnails or exports.

## Copy image pixels

- **Select all** (Command+A / Ctrl+A) selects the entire visible image. Find it beside Copy in the small dropdown, in the Selection panel, or under **Select** in the image’s right-click menu. A contrasting dashed boundary shows the selection. The footer reports the exact copy dimensions after image transforms. Escape or **Deselect** clears the selection. These boundaries never appear in copied, exported or saved pixels.
- **Copy image** or **Copy selected area** in the image’s right-click menu (also **Command+C / Ctrl+C**) copies the selected pixel area, or the whole visible image when no area is selected. Selecting an annotation alone still copies the whole image. All visible edits, including image geometry, are included. The duplicate Copy whole image action has been removed.
- Copy keeps the editor steady while composing the image. A quiet **Copied to clipboard** confirmation and pixel dimensions appear beside Copy for four seconds after success; the footer keeps the details. Slow copies show **Copying to clipboard…**. There is no full-editor dimming for Copy.
- **Cut** in the Selection panel or image menu (**Command+X / Ctrl+X**) copies the selected area first, then clears it to transparency as one undoable, editable layer. Use edges/corners or **Adjust boundary** to change the selection before cutting. Cut requires a pixel selection; use Select All for the entire canvas. Rectangular, lasso and color masks are retained, and the original image stays in the project. A failed clipboard write leaves pixels untouched; editing the document while a cut is pending cancels only its removal step. On Mac, both Command and Control work for image Copy/Cut/Paste; focused text fields retain their normal text shortcuts.
- To select every annotation on the canvas, press **Command+Shift+A** on Mac or **Ctrl+Shift+A** on Windows. You can also right-click the canvas and choose **Select → Select all annotations**, or open **Layers → Layer help → All annotations**. The floating **Object actions** menu works on the current selection. Text fields keep their normal Select All behavior.
- Draw a rectangle or lasso with **Select**, then use **Copy** or **Command+C / Ctrl+C**. Lasso and Magic Wand copies retain transparency outside the selection, including holes and disconnected color regions. Paste into any app that accepts images.
- **Command+V / Ctrl+V** on a Bediz canvas inserts clipboard pixels at their original size as a separate, centered image layer. The canvas expands with transparent space if needed. Drag an image layer beyond any canvas edge to expand it further when released. Move it, resize it, change opacity, hide it, or delete it without changing the original. Save as `.myimage` to retain the layer. In an empty Editor, **Paste image** creates a new document.
- Pasting plain text on an open canvas creates a centered, editable text box using the remembered Text tool appearance. Line breaks are preserved; double-click to edit and drag to move. It stays editable in `.myimage` projects and can be undone in one step. Pasting while editing a text field inserts text into that field. If the clipboard contains both image pixels and accompanying text, the image takes priority.
- Paste keeps the editor enabled while reading the clipboard. If the image changes during that read, it asks you to paste again instead of applying stale placement.
- Raster clipboard layers are bounded to 64 megapixels and 16 MiB of lossless PNG per layer, with a 32 MiB encoded artwork budget per project. Large pasted layers can be copied as pixels; editable annotation clipboard payloads retain their separate 4 MiB limit.

## Extract text from an image or selection

Right-click the image and choose **Extract text…**, or use the same action in the Selection panel. With no pixel selection, it reads the whole visible image. To read only part of the image, use **Select** to draw a region first. Recognition runs in the background on visible pixels, including image edits, annotations and any selection masks. The review dialog identifies whether it is reading the whole image or a selection. An editable preview preserves line breaks; choose **Copy text** to copy it, or **Close** to return to the image. Recognition does not modify your project or replace the clipboard automatically.

To copy text directly from another app, open **Capture Now**, choose **Text**, and select a screen region. Choose **Copy text** (or release the selection if capture-on-release is enabled). Bediz recognizes and copies the text directly, without opening the Editor or saving an image/project in the Library. Empty regions, errors and cancellation leave the previous clipboard intact; a clipboard failure offers **Retry copy**. Your normal image-capture destination and pointer preferences are retained.

Both routes can be canceled. A stalled recognition request stops waiting after 30 seconds and offers a retry instead of leaving the interface spinning indefinitely.

Text recognition uses Apple Vision on macOS and Windows’ native OCR service on Windows. Processing stays on the computer. Language availability and accuracy depend on the installed operating-system models; the Mac recognizer queries supported languages and enables Turkish and English when available. Windows uses its installed user-language recognizer, with a fallback to an installed language. Install the corresponding OCR language capability in Windows Language options if needed. Microsoft officially supports its OCR API for apps with package identity; the Setup/portable edition attempts the same native API and provides Store/language guidance if Windows rejects it. Very large selections are resized to the native recognition limit. Review text before pasting, especially names, punctuation and complex layouts.

## Copy and paste annotations

Select annotations or a group in **Edit**, then right-click a selected object and choose **Copy editable annotations**. Open another image, enter **Edit**, and choose **Paste** or press **Command+V / Ctrl+V**. Text fields retain their usual text copy/paste behavior.

- Paste adds an independent, selected copy at the center of the destination’s current crop. Original-pixel dimensions, colors, opacity, text, font sizes, pen samples, callout pointers, step numbers, effect strengths, layer names, visibility, locks, and relative stacking order are retained.
- Destination image rotation and resizing apply to the pasted artwork as they do to other annotations. Large selections may extend beyond the destination canvas; their geometry is preserved.
- Copied groups receive fresh identities on every paste, including when the destination already contains groups. Copying one member copies just that annotation and retains its inherited visibility/lock state. Multiple selected members can retain their group together.
- Hidden or locked copies stay hidden or locked; Layers opens automatically so you can reveal or unlock them. Paste adds one undo step. Changing the pasted objects never changes the source image or clipboard snapshot.
- Save the destination as **`.myimage`** to reopen and edit the pasted annotations later. New shapes are retained in project version 9.

When copying selected annotation objects, the system clipboard carries a versioned MyImage text payload containing their editable data. It survives switching images; copying other content replaces it. Paste accepts Bediz annotation selections and validates their size and contents before changing the destination.

## Layers

Open **Properties** and click the **Layers** icon in the panel header. Compact rows show each object’s shape/tool icon and name, with eye and lock controls alongside it. Groups expand into member rows, with frontmost objects first. Select artwork to reveal Rename, Group/Ungroup, Duplicate and Delete; the small ordering controls move it through the stack. Hover an icon for its action.

- **Rename:** select an annotation or group and choose **Rename…**, or double-click its name. A blank name restores its automatic label.
- **Show:** hide or reveal the selected layer. Hiding a group preserves each member’s own visibility setting. Hidden layers stay editable in the project and are omitted from the canvas, viewer, thumbnails, and every export format.
- **Lock:** protect a layer against moving, resizing, appearance changes, erasing, deletion, grouping, and reordering. Group locks protect every member. A collective edit containing any locked member is blocked; select an unlocked member row to edit it separately. Names and visibility remain adjustable while locked.
- **Order:** use **Move backward / Move forward** to move one stack position, or **Send to back / Bring to front** to move to either end. On the canvas, hover over the selected object's **Layer order** stack icon, then click a command. Selecting a group in Layers moves its members together while retaining their relative order.
- Click a group row to select its members, or a member row to select just that annotation. Shift-click adds or removes layers from the selection. Hidden and locked layers remain selectable here.

Every layer change supports undo and redo. Saving and reopening `.myimage` retains names, individual and group visibility, locks, stacking order, and editable artwork. Save As in an image format produces a flattened copy; keep the project to make later changes. Global crop, rotate, and resize still affect the whole image, including locked layers.

## Quick Effects and compact workspace

Click the info icon beside **Selection**, **Layers**, **Presets** or **Quick Effects** for tips. Choose **Hide all panel info icons** in any of those popups to hide the four icons together. Use **Calico → Settings → Workspace → Show panel info icons** to turn them on or off across projects.

Open **Quick Effects** from the panel header or the canvas footer. Visual cards apply **Soft shadow**, **Floating**, **Ink border**, **Calico border** and **Grayscale**. Shadow opacity, softness and offset use sliders; Border offers width, a color picker and swatches. Effects style the entire composition while retaining the original image and editable annotations in the project.

Borders and rectangular frame shadows add transparent canvas space around the current image frame. Changing effects reuses that frame, preventing cumulative padding. **No effects** removes styling; the extra canvas remains available. Undo restores both styling and canvas size. Preview, copying, Library thumbnails and every export format include the effects. Grayscale preserves alpha and leaves the border’s independently chosen color intact.

The footer exposes **Fit** and a clickable zoom percentage with common sizes and a slider. These change the view only. Recents keeps its show/hide toggle, uses one compact header and smaller thumbnail cards, and shows selection actions only when files are selected. Refresh and help use icons; full filenames and paths remain in hover tips. Ctrl/Command-click, Shift ranges, right-click actions and stable opening order are unchanged.

## Image and canvas tools

Open **Image ▾**, beside **Save as…** in the Editor header. The same operations are available by right-clicking the canvas. They affect the image and its annotations together while preserving the original pixels and separate annotation objects.

- **Crop:** drag a rectangle on the canvas, then apply it. Cancel leaves the project unchanged. Cropped-out pixels and annotations remain in the project and can be restored with **Restore full image** in the crop inspector.
- **Correct page…** places four corner handles over the original photo and previews the squared page. Turn on **Clean paper** to even out shadows, then apply the correction. The photo and corner positions are saved in the editable project. For pages you plan to mark up, square the photo before adding annotations.
- **Resize image:** enter the output pixel dimensions. **Lock aspect ratio** is enabled initially; turn it off to stretch the image. Apply commits one undoable edit.
- **Canvas size:** shrink or enlarge the visible canvas at exact output dimensions without scaling the artwork. Choose an anchor: Top left changes the right/bottom edges; Center distributes changes around the image. Content outside the canvas is hidden, not deleted; enlarge it again to reveal the original pixels and editable objects. Pasting or dragging an image layer beyond an edge also expands the canvas. Canvas growth and layer placement share one undo step. In Fit mode, moving a pixel selection past an edge fits the whole growing canvas into view while the mouse is held. Pinch in/out over the Editor or View-only canvas to zoom around the pointer; Control-scroll also works. Pinching switches from Fit to manual zoom without editing the image.
- **Rotate left / right / 180°:** rotate the entire composition. A quarter-turn swaps the output width and height.
- **Rotate canvas…:** drag the preview in Properties, enter an angle, or align a straight edge bordering transparency horizontally or vertically. The whole canvas and its editable layers turn together. To turn only part, draw a region and choose **More → Rotate selection…** for the same controls. Use **Region layers** to choose which layers rotate.
- **Flip horizontal / vertical:** mirror the whole composition along the displayed axis. Original pixels and individual annotation objects remain editable.
- **Reset image edits:** restore the full original size and orientation without deleting annotations. Undo can restore the previous image settings.

**Save project** keeps these settings editable after reopening. Repeated resizing always starts from the original image rather than an already resized copy. Annotations stay anchored in original-image coordinates and follow the crop, rotation, and resize. Hidden annotations remain available in the Layers panel. Viewer previews, project thumbnails, and all export formats use the edited result.

Projects preserve the original crop, transparent canvas margins, cut-out strips, quarter-turn rotation, horizontal/vertical mirroring, and output resizing. Output dimensions must be nonzero, at most 32,768 pixels per side, and at most 100 million pixels in total. Exported files contain the finished result. Keep the `.myimage` file to revise the original or annotations later.

Draw a pixel selection with **Select**, then choose **Adjust selected area**. Use **Lift shadows**, **Reduce highlights**, and **Feather edge** to blend the correction into the image. The adjustment is an editable layer that follows the selection's shape and can be reopened from **Layers**.

## Editor tools and quick styles

Unpin the **Properties** panel and drag the dotted grip in its header to move it around the canvas. Pin it to dock it on the right.

Edit keeps annotation tools in a top toolbar. Selecting **Arrow**, for example, opens **Arrow → Quick styles → Tool properties** in the right panel. Open **Image** beside the **Properties** icon for whole-image and canvas operations. Right-click the displayed image for these operations plus Undo/Redo, Copy/Cut/Paste and zoom controls. The small **Image actions** menu below the canvas offers the same commands. Choose a visual style, then draw; selecting an existing annotation lets you restyle it in one undoable action. Styles adjust the relevant colors, thickness, fill, text size, or effect strength while keeping the object's content, geometry, and group/layer settings. Locked artwork cannot be restyled, and multi-selections retain their arrangement controls. Text, arrows, shapes, steps, callouts, highlighters, pen, blur, and pixelate each have contextual choices; Eraser has its own size controls.

Choosing a drawing tool returns to its properties automatically. The compact inspector shows only that tool’s options until artwork is selected; grouping, alignment, duplicate and deletion controls appear with a selection. Quick styles are built-in starting points; use Presets to save your own reusable artwork. Inserted or restyled annotations remain editable in `.myimage` projects. Zoom, opacity, privacy strength, and JPEG quality use a shared slider with a thin track, small white thumb, and a larger invisible interaction target. Opacity, privacy strength, and JPEG quality also have editable numeric fields.

## Style Brush, Measure and Color Inspector

All three tools are in **More tools**. Their controls use the existing Styles panel; **Done** or **Escape** returns to Select.

- **Style Brush:** click a source annotation, then click compatible targets to copy appearance. Shapes can share styles; other annotation kinds match their own kind. Right-click an annotation and choose **Style Brush** to use it immediately as the source. Option/Alt-click or **Pick another style** selects a new source. Text, positions, arrow bends, layer/group settings and step numbers stay with the target; locked targets are protected. Each application supports Undo.
- **Measure:** drag between two points to read distance, width and height in output image pixels, independent of display zoom. Choose Free, Horizontal or Vertical; Shift constrains a free measurement to an axis. **Copy measurement** copies the readings. **Add dimension annotation** adds a grouped editable line and text in one undo step. The label records the measured value when added; it does not automatically recalculate after later edits. Measuring alone does not modify the project.
- **Color Inspector:** click a pixel to sample the current full-resolution composition, including annotations, masks and privacy effects. Copy HEX/RGB (including alpha when present), apply the color to selected editable artwork, or choose **Use with drawing tool…** to remember it for subsequent drawing. Callouts/steps also offer their separate text color. Sampling and copying do not edit the project. Processing stays local; a result from an image that changed while sampling is discarded.

## Reusable annotation presets

In **Edit → Presets**, select annotations or a group on the canvas or in Layers, then choose **Save selection as preset…** and enter a name. The compact, searchable two-column gallery shows artwork previews, names and object counts. Double-click a card, or select it and choose **Insert preset**, to add an editable copy to the current image; **Rename…** and **Delete…** manage the saved library. Deletion asks for confirmation and leaves inserted copies intact.

Presets retain annotation types, text, colors, thicknesses, freehand paths, callout pointers, group membership, layer names, visibility, and locks. Each insertion creates independent groups, selects the new artwork, and can be undone in one step. Hidden or locked copies open in Layers so you can show or unlock them. Copies are centered in the destination crop at their original pixel sizes; the destination's rotation and resize apply normally. Very large presets may extend beyond a smaller image. Editing a copy does not update the preset.

Save the destination as a **`.myimage` project** to retain the inserted annotations as editable objects. The project contains the objects themselves and does not depend on the preset library. The local library persists across app restarts in the platform application-data folder as `annotation-presets.json`; open the help icon and hover **Saved on this computer** to see its path. Demo mode uses a separate library in the temporary `MyImage-demo` folder. **Refresh** picks up external changes. The library supports up to 128 presets and 16 MiB total, within the existing per-project annotation limits. Presets contain annotations only, without source image pixels. Blur/pixelate presets show a descriptive preview because their appearance depends on the destination image.

## Steps, callouts, and highlighting

- **Step:** click to place numbered markers in sequence. The inspector changes a selected marker’s number, size, fill color, and number color. Moving, deleting, or reordering a marker preserves its number; new markers continue after the highest existing number.
- **Callout:** drag a speech bubble, then edit its text in the floating text editor. Move the bubble and its pointer together, resize the bubble with the corner handles, or drag the pointer tip independently. Text wraps and scales down to fit the bubble; the inspector controls its preferred size and colors. Enlarge the bubble or shorten the text if it cannot fit.
- **Highlight:** drag a translucent rectangle over text or an area. Adjust its color and opacity in the inspector. Overlapping highlights combine in layer order.

These are separate editable annotation objects. Select, move, resize, raise/lower, delete, undo, and redo work as with existing annotations. They follow image crop, rotation, and resize, appear in thumbnails and all export formats, and remain adjustable after saving and reopening a `.myimage` project. Blur or pixelate layers above them also obscure them.

## Freehand pen and eraser

- **Pen:** drag to draw a stroke, or click for a round dot. Adjust the pen color and thickness in the inspector. Pen stays active so you can draw several strokes in succession.
- **Select:** choose a stroke on the canvas or in the Layers panel to change its color or thickness, move it, resize it with its handles, or change its layer order.
- **Eraser:** choose a size and drag across pen marks. It removes touched sections of freehand strokes; surviving pieces remain separate editable strokes. The original image and other annotation types are unaffected. One Undo restores an erasing gesture.

Pen paths follow image crop, rotation, and resize and appear in previews, thumbnails, and all exports. Save a `.myimage` project to retain the paths, colors, and thicknesses for editing after reopening. Undo/redo history lasts for the current session.

## Blur and pixelate

Choose **Blur** or **Pixelate** in Edit, then drag a rectangle over the area to obscure. The inspector adjusts **Blur strength** or **Block size** from 2–128 original image pixels. Use Select to move a region or drag its corner handles to resize it. The annotation list selects overlapping regions; Lower, Raise, Delete, Undo, and Redo work as with other annotations.

Effects act on the image and annotations below them. An annotation above an effect remains visible. Crop, rotation, and resize apply afterward, keeping every region attached to the original image. Save a `.myimage` project to retain the region, effect type, strength, and stacking order for later editing.

The editor displays a bounded current composition immediately and refines it in the background, avoiding dark flashes after paste or during pixel moves. It never reuses an outdated cut/redaction preview or exposes raw source pixels. The view-only mode still uses a neutral placeholder while its background preview loads. Previews and thumbnails are bounded approximations, while exports apply effects at full resolution. Inspect the exported copy at full size before sharing: blur and pixelation obscure detail but do not guarantee unrecoverable redaction. **Share the exported image or PDF; the editable project retains the original sensitive pixels and annotations.**

## Save As: projects, images and PDF

Choose **Save As…** (Command/Ctrl+Shift+S), select a format and its options, then choose **Save…** to pick the destination. Select **Bediz project** to retain editable layers, or choose an image/PDF format for a flattened copy. For image and PDF copies, **Output size** defaults to 100% of the current edited dimensions. Choose 75%, 50%, or 25% to make a smaller copy, and enable **Crisp text** to sharpen fine edges after resizing. **Preview at 100%** shows the resized output at actual pixel size and can be dragged to inspect details.

| Format | Options and behavior |
| --- | --- |
| Bediz (`.myimage`) | Original pixels and editable annotations, together in one project. |
| JPG (`.jpg` or `.jpeg`) | Quality 1–100, default 90. Transparent pixels use the chosen background color, initially white. |
| PNG | Lossless; keep transparency or flatten against the chosen background color. |
| GIF | A single frame with up to 256 colors. Fully transparent pixels can stay transparent; partially transparent pixels use the selected background. Disable transparency for an opaque copy. |
| HEIF (`.heif` or `.heic`) | Real native HEIF encoding, quality 1–100 (default 90), with a background color for transparent pixels. Requires an installed operating-system encoder; unavailable encoders disable this choice's Save button. Windows may require Microsoft's HEIF/HEVC codecs. |
| TIFF (`.tiff` or `.tif`) | Lossless Deflate compression; optional straight-alpha transparency. |
| WebP | Lossless; optional transparency. Each side must be at most 16,384 pixels. |
| PDF | One page, with **Image size**, **A4**, or **US Letter**. Optional transparency or a background color. Image size uses 96 dpi and scales unusually large pages to PDF limits. A4/Letter fit the image within margins and choose the page orientation automatically. |

The last successfully used quality, background, transparency and PDF page-size options are remembered. **Reset to 90%** restores the default quality. PNG, TIFF and WebP remain lossless, so they do not offer a misleading quality slider. There is no separate Export entry.

An image/PDF copy does not replace the active editable project or mark its pending edits as saved. Cancel leaves the document intact; encoding failures never replace an existing destination with a partial file. Exporting a copy keeps the editable project in Recents and Library. **PDF is output-only**; reopen the corresponding `.myimage` project to continue editing. HEIF images can be opened using the native decoder.

## Background behavior and permissions

Closing the main window or selecting **Background** keeps Bediz running in the menu bar/system tray. Choose **Open Editor** to return. **Quit** in the window or **Quit Bediz** in the tray menu exits and releases the shortcut. If tray initialization fails, Bediz keeps the window available instead of hiding it.

If another application owns the capture shortcut, Bediz identifies the unavailable chord. You can still capture with the button or tray menu. Free the shortcut in the other application and select **Retry shortcuts**.

On macOS, restart Bediz after changing keyboard layouts. If the chosen key cannot be resolved in the active layout, Bediz reports the shortcut as unavailable. You can choose a different key from Capture Now.

On macOS, an explicit capture action lets ScreenCaptureKit perform its authorization check and may open a system consent dialog. **Allow screen capture…**, when shown, also requests access. Enable Bediz under **System Settings → Privacy & Security → Screen & System Audio Recording** (called **Screen Recording** on some releases), then quit and reopen the same app bundle if macOS requests it. Running through `cargo run` can associate access with the terminal or launcher; use the app bundle for normal testing. Startup and display enumeration do not request permission. The permission indicator is a hint; a successful capture is the end-to-end check.

Use the same persistent signing certificate for every installed update. The older ad-hoc build's authorization does not transfer to the new certificate: that transition needs one fresh grant. If an old grant remains stale despite permission toggling and a restart, a targeted reset followed by a fresh grant may be needed. **Obtain the user's explicit consent before resetting permission**, because this removes Bediz's saved Screen Recording decision. With Bediz quit, the manual command is:

```sh
tccutil reset ScreenCapture com.myimage.app
```

Reopen `/Applications/Bediz.app`, explicitly request capture, grant permission in macOS, and restart if requested. This command targets Bediz for the current user; it needs no `sudo`. Permission resets must never run automatically during startup, builds, or packaging. See Apple's [resetting access to protected resources documentation](https://developer.apple.com/documentation/xcode/resetting-access-to-protected-resources-in-macos).

macOS capture uses **ScreenCaptureKit's `SCScreenshotManager`**, which requires macOS 14 or later. Windows uses **GDI `BitBlt` through `xcap 0.9.8`**. `xcap` also supplies display metadata on both platforms. There is no legacy CoreGraphics screenshot fallback on macOS, and Windows Graphics Capture is not implemented. Capture errors are reported; permission failures do not produce substitute blank images. Secure/protected content and HDR fidelity are not guaranteed by this milestone.

On macOS, mirrored displays are matched automatically as the same desktop; no monitor-name selection is needed. Capture refreshes display IDs and bounds after any timer delay so changes made while Capture Now is open are reflected in the selection overlay. If a specifically selected display disconnects, Bediz asks you to select another one. With Any display, the overlay remains available on working monitors.

## Development and validation

```sh
cargo test
cargo run -- --demo
```

`--demo` substitutes a generated 1600 × 1000 test image for screen pixels. It exercises selection, masks, saving, and viewing without requesting Screen Recording access. Every demo launch starts with isolated defaults and an output folder at the system temporary directory's `MyImage-demo` subfolder; it does not load or persist normal settings. Demo success does not validate real capture, monitor placement, permissions, or global shortcuts.

The regular suite includes synthetic checks for disconnected and slow monitors, 50,000 Library items, long Shift selections, repeated scrolling, save failures and video edits around the project size limit. See [performance checks](PERFORMANCE.md) for reproducible benchmarks.

See [release validation](RELEASE-VALIDATION.md) for the manual desktop checks and verification record.

On an unlocked Mac, the graphical memory test sends five capture commands to a signed debug build. It reports the time from each command to the native overlay becoming visible. This excludes physical keyboard input. It takes real screenshots, simulates a Region drag inside each overlay and stores the results in a temporary library. It measures resident Metal buffers while the editor is hidden and checks twice that they return to baseline after each capture. At most three editor buffers may remain. Build a debug app with a Developer ID signing identity using `cargo run -p xtask -- bundle --debug`, grant that app Screen Recording access, and run `cargo test --locked --test macos_capture_buffers -- --ignored --nocapture`. Set `BEDIZ_CAPTURE_TEST_APP` if the signed bundle is outside `target/bundle/debug/Bediz.app`.

For a timing check, build the signed debug bundle with `CARGO_PROFILE_DEV_OPT_LEVEL=2`. Run the same graphical test with `BEDIZ_CAPTURE_MAX_MS=800` to flag any individual capture that takes longer than 800 ms to show the overlay. Leave this variable unset when testing buffer use with unoptimized builds.

### Play with Calico

Open the bottom-right Calico menu and choose **Play with Calico** for a five-second surprise. Each round shuffles through ten scenes. To play a favorite directly, open the filmstrip beside the button and pick Butterfly chase, Instant photo, Box surprise, Skateboard, Balloon ride, Yarn dash, Bunny hops, In orbit, Peekaboo or Zoomies.

Press **Esc** to stop early. You can keep editing while Calico plays. The animation stays out of images, clipboard copies and exports. Starting a capture, hiding Bediz or opening a dialog stops the animation.

## Releases, installation and updates

Get official packages from [GitHub Releases](https://github.com/gokcol/Bediz/releases), also linked in the calico App menu. The releases include an Apple Silicon macOS build and a Windows x64 build labeled **UNTESTED**. Windows artifacts are not code-signed and have not had interactive capture/clipboard/installer testing.

On Mac, save your work and quit Bediz or the previous SkyImage/MyImage app, open the disk image, and drag Bediz into Applications. When upgrading from a previous name, open `/Applications/Bediz.app` and verify your projects and settings, then move the old SkyImage.app or MyImage.app to Trash so only the current app remains. The bundle identifier and data folders are unchanged. To uninstall, quit the menu-bar app and move `/Applications/Bediz.app` to Trash; captures, projects and local preferences/recovery remain intact. Login startup is opt-in in Settings. **Quick Start & Hotkeys** in the App menu reopens the guide.

For maintainers, `cargo run -p xtask -- install` installs the prepared local bundle transactionally: it requires a newer build, verifies the distributor signature and Gatekeeper acceptance, refuses running apps, byte-verifies the staging copy and rollback ZIP, and restores the previous app on failed verification. It preserves one rollback ZIP under `backups/` and never changes user data or TCC permission records. `--allow-signing-migration` explicitly permits the one-time transition from local development signing to the official Developer ID; macOS may require a fresh Screen Recording grant for that transition. Future releases keep the same Developer ID. Updates are downloaded deliberately through GitHub Releases; the app does not silently download or replace itself.

Public macOS packages use `MYIMAGE_DISTRIBUTION=1 MYIMAGE_SIGNING_IDENTITY=<certificate-fingerprint> cargo run -p xtask -- bundle`, followed by `cargo run -p xtask -- notarize <existing-keychain-profile>`. This enables the hardened runtime and timestamp, submits to Apple, staples and validates the ticket, assesses Gatekeeper acceptance, and rebuilds the ZIP with the stapled app. Credentials stay in the macOS Keychain and must never be committed or uploaded to GitHub.

### Direct canvas handles

The post-capture **Selection** panel uses illustrated Rectangle, Lasso, Select all and Deselect tiles. Selected areas expose compact width/height fields, an aspect-lock icon and visual Boundary/Pixels drag choices. Copy, Cut, Delete, Blur, Pixelate and Fill are grouped as icon tiles; unavailable actions stay disabled. Hover for shortcuts and details, or open the panel's information button for selection help. Cut and Delete still leave transparency, and edits retain their existing layer and undo behavior.

Eight small square handles surround the canvas in Editor. Drag a corner or edge midpoint to resize the canvas with a live dimension readout. The zoom and artwork stay fixed while dragging, including in Fit mode; the view settles after release. Hold **Shift while dragging a corner** to preserve the canvas aspect ratio with the opposite corner fixed; hold **Command on Mac / Ctrl on Windows** to resize around the center, optionally with Shift. Modifiers can change during the gesture. Edge midpoints still resize one dimension. Artwork keeps its size: new space is transparent and shrinking hides content without deleting it. Grow the canvas again to reveal it, including after saving and reopening a `.myimage` project. Press Escape to cancel; a completed drag is one Undo step. Deselect a pixel region to reveal canvas handles, so region handles retain priority.

**Image → Canvas size…** opens a compact **Resize canvas** dialog. Enter exact pixel dimensions, or enable **Use relative dimensions** and enter positive amounts to add space or negative amounts to trim it. The nine-position Placement grid determines where existing artwork stays; the default is Center. The dialog shows the resulting dimensions before applying. Cancel and Escape keep the document unchanged; applying preserves the chosen Fit/manual view mode and supports Undo.

Recents and cached Library thumbnails check file availability in the background while visible. Files deleted externally are removed from navigation and selection automatically, including persisted recent references. Missing-file actions clear stale entries without repeated filesystem errors. This never closes the in-memory image or discards unsaved edits; unreadable or corrupt files are not treated as missing.

Quick Effects includes reversible torn, wave, sawtooth and rounded edges, with depth/radius and individual side controls. Borders and shadows follow the styled edge. The compact Recents header also contains icon-based image tools, Fit, zoom percentage and Effects. Library uses a compact collection/date sidebar and a search/sort header; the calico App menu groups shortcuts and interface-size settings in a compact Studio Contrast panel.

Effect Styles also includes Perspective, Reflection, Fade to transparency, Sepia/Warm/Cool/Invert filters, and brightness/contrast/saturation adjustments. These compose without flattening layers and are saved in project version 21. App → About Bediz credits Orhan Gökçöl and shows version/build details.

The Recents filmstrip uses an icon-only chevron to expand or collapse, with Show/Hide recents tooltips.

Line styles use icon previews in the floating controls and properties panel: Solid, Dashed, Dotted, Dash-dot and Long dash. The same editable patterns apply to 2D and 3D shape outlines, and remain intact in projects and exports.

### Text paths and finishing tools (2.2.0)

In **Text → Styles**, enable **Text on a path** for new or existing text. Choose horizontal, vertical, diagonal, circle, square, or a custom path. Custom paths have draggable points and a drawing pad. Adjust dimensions, rotation, letter spacing, and distance; place text **Over**, **On**, or **Below** the path. The path can be hidden or have its own color, opacity, and width. Text remains editable, with optional fitting for long text.

**More tools** includes **Connected Arrows**, **Smart Erase / Repair**, **Edit Screenshot Text**, and **Redact for Sharing**, alongside Style Brush, Measure, and Color Inspector. Connections follow object moves and resizing, with straight, curved, and elbow routes. Arrow properties group the Line, Arrow, Double Arrow, Elbow and Straighten icons under Routes; width is adjusted with the slider. Repair previews either surrounding-color interpolation or a neighboring clone before applying. Screenshot text is recognized locally, then replaced with an editable text layer and a grouped background patch; font/color estimates can be adjusted. Redaction adds opaque covers and offers a flattened image copy. Share exported images, since editable project files retain original pixels.

**Color Inspector** shows a fixed pixel-grid magnifier over the canvas and can pick a color anywhere on screen. macOS uses the native screen color sampler; Windows uses temporary display snapshots with a magnifier. Screen samples are not saved to the Library. Compare Images is not included.

### Library date groups and selection

Choose a year, month or day in Library to display all projects in that interval. The gallery separates projects by date with year/month/day headings and counts, in both grid and list views. Sorting applies within each day. **Select all** selects the projects in the displayed interval and active search/filter; **Deselect** clears them. Each project has a checkbox for adding or removing it individually. Each date separator also has a checkbox: select all projects displayed for that day, or deselect that day while preserving selections on other days. A dash indicates partial selection; clicking it selects the whole displayed day. Drag across the gallery to select a rectangle; Shift adds, Command/Ctrl toggles, and Escape cancels a drag. Dragging at the top or bottom scrolls to more projects. These controls select projects without opening them; double-click or Open in Editor still opens a project.

Right-click an annotation to see actions for that object. Use **Transform** to rotate an arrow or shape, **Arrange & Layers** to reorder or lock it and **Select** for selection commands. **View** contains zoom controls and **Image** contains whole-canvas edits. The menu adjusts to the window edges and scrolls when space is limited.

Under **Image**, **Resize image…** opens the detailed size dialog (Command/Ctrl+Shift+R while the canvas has focus); **−/+** beside it changes the current output size by 10% per click and keeps the menu open. Fit/manual zoom is retained, and the new pixel dimensions appear briefly on the canvas. The dialog supports **Pixels** and **Percent**, with optional aspect-ratio locking. Percentage values and the 25%, 50%, 125% and 150% presets use the image size when the dialog opened; **Set to original** restores the unscaled canvas. Switching units keeps the same pixel dimensions. Choose the desired size, then **Apply resize**. Resizing preserves the current crop, orientation and editable annotations. Rotate and Flip apply to the whole canvas. Choose **Reset image edits** to restore the original image geometry.

Undo and Redo buttons stay visible beside the image controls and become available when history exists. Command/Ctrl+Z and Command/Ctrl+Shift+Z (also Command/Ctrl+Y for Redo) work after menu and toolbar actions; text fields retain their own local undo. Image and annotation history survives autosave within the open project session.

### Import Snagit projects

In **File**, choose **Open…** or **Open Project…** and select a single-page **.snagx** file. Bediz imports its full-resolution background and supported editable text, arrows, basic shapes, callouts, image layers, pen strokes, highlights and standalone Magnify lenses. Retina pixel density, stacking order, transparency and supported hidden/locked states are retained. Text uses Bediz's fonts; an import-notes dialog discloses font, outline, shadow or other style approximations before continuing.

The result saves automatically as one `.myimage` project. Recents and Library show that project; opening the same Snagit source resumes the converted project. The `.snagx` original is never rewritten or deleted with its converted project, even if it was placed inside the existing `MyImage` storage folder. Cropped background pixels are retained so enlarging the imported canvas can reveal them again.

This initial importer supports the single-page version-1 `.snagx` archive format. Native Mac-generated files were verified; Windows-generated `.snagx` compatibility has not yet been independently tested. Legacy `.snag`/`.snagproj`, multi-page/template projects, whole-image effects, rotated objects, unsupported groups/styles and linked Magnify lenses are not converted. Unsupported content stops the import with an explanation instead of silently dropping objects. Ungroup or simplify a copy in Snagit, or export a PNG if preserving the flattened appearance is sufficient.
