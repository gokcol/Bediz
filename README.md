# Bediz · Screenshot & Screen Recorder

Capture a scrolling spreadsheet, mark a detail with an arrow or record up to four windows in one MP4. Bediz keeps editable projects on your computer. It’s free on Mac and Windows and requires no account.

**[Download Bediz](https://bediz.gokcol.online/download/)** · [Microsoft Store](https://apps.microsoft.com/detail/9PL3HWB23J38) · [Video tutorials](https://bediz.gokcol.online/help/) · [What’s new](https://bediz.gokcol.online/releases/) · [Support](https://bediz.gokcol.online/support/)

[![Bediz editor with an editable arrow and outline highlighting Friday on a weekly chart](website/assets/marked.webp)](https://bediz.gokcol.online/features/)

## Get started

Explore the interactive [Library tour](https://bediz.gokcol.online/library/) and [annotation examples](https://bediz.gokcol.online/annotations/), or see [touch controls](https://bediz.gokcol.online/help/#touch) for finger and pen input.

| What you want to do | Where to start |
| --- | --- |
| Capture just one app | [Take a window screenshot](https://bediz.gokcol.online/help/#first-capture) · 20 seconds |
| Show someone where to click | [Highlight a detail with an arrow and a box](https://bediz.gokcol.online/help/#mark-up) · 24 seconds |
| Explain a sequence | [Add a callout and numbered steps](https://bediz.gokcol.online/help/#callouts) · 24 seconds |
| Hide a private detail | [Blur a value and check the exported copy](https://bediz.gokcol.online/help/#blur) · 20 seconds |
| Browse saved work | [Find a screenshot in Library](https://bediz.gokcol.online/help/#find) · 24 seconds |
| Document a process | [Make a guide with Step Recorder](https://bediz.gokcol.online/help/#steps) · 24 seconds |
| Group related screenshots | [Move projects into an album](https://bediz.gokcol.online/help/#albums) · 24 seconds |
| Capture a long page or a wide spreadsheet | [Use scrolling capture and Panorama](https://bediz.gokcol.online/help/#scroll) |
| Show multiple windows in one video | [Set up a recording](https://bediz.gokcol.online/help/#recording) |

Keep the `.myimage` project to change the annotations later. For sharing, use **Save As** to export an image or PDF. Check for private information first, especially in full-screen captures and recordings.

## What’s new in 6.1

- **Choose which albums appear during capture.** Open an album and toggle **Show in capture list**. You can include more than ten albums. Hidden albums still accept manual moves.
- **Move projects from Recents or Library.** Select one or more images, choose **Move to Album**, then double-click a cover to review the move. Confirm or go back. Undo is available after a move.
- **Find a command or a tutorial.** Press **⌘ K** on Mac or **Ctrl K** on Windows, type a task and use the arrow keys and Enter. Search for **Quick start** to reopen the welcome guide. **F1** opens help for your current screen.
- **Capture slow pages.** Automatic scrolling waits longer for the first visible movement before pausing.

## Install and update

| Platform | Options |
| --- | --- |
| Apple silicon, macOS 14 or newer | [Notarized DMG or ZIP](https://bediz.gokcol.online/download/) |
| Windows x64 | [Microsoft Store](https://apps.microsoft.com/detail/9PL3HWB23J38), [installer or portable ZIP](https://bediz.gokcol.online/download/) |

Open the Calico menu for **About Bediz**, **What’s New** and **Check for Updates**. Store installations use the corresponding Store. [GitHub Releases](https://github.com/gokcol/Bediz/releases) has direct downloads and checksums.

Visit [bediz.gokcol.online](https://bediz.gokcol.online/) or use the shortcut [capture.gokcol.online](https://capture.gokcol.online/). Both take you to the same site.

## Development

Bediz is a native Rust app built with egui, winit and wgpu. The repository pins the compiler through rustup. Use Xcode 26 or later on macOS, or Visual Studio C++ build tools and a Windows SDK on Windows.

```sh
cargo run --locked
cargo test --locked --workspace --all-targets
```

- [Detailed reference and earlier releases](docs/REFERENCE.md) · [Performance checks](docs/PERFORMANCE.md) · [Release validation](docs/RELEASE-VALIDATION.md)
- [macOS signing](packaging/macos/SIGNING.md) · [Windows packaging](packaging/windows/README.md) · [Store packaging](packaging/windows/msix/README.md) · [Website and tutorial production](docs/SHOWCASE.md)
- [Privacy](PRIVACY.md) · [License](LICENSE) · [Artwork credits](assets/stamps/ATTRIBUTION.txt) · [Artwork license](assets/stamps/LICENSE-GRAPHICS)
