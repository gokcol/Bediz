# Bediz website and tutorials

[bediz.gokcol.online](https://bediz.gokcol.online/) serves the public release. [capture.gokcol.online](https://capture.gokcol.online/) preserves the path and query string and redirects to it. A local test build can be newer than the public downloads. Keep the public media and version tied to the published GitHub release.

## Preview the site

Run these from the repository root. The page generator only uses the Python standard library, the bundled assets and the project privacy document. Browser checks use Node, Playwright and a local Chromium installation. Set `CHROME_BINARY` if the browser is outside Playwright’s normal location.

```sh
python3 -B website/build.py
node website/check.cjs
python3 -m http.server 8080 --bind 127.0.0.1 --directory dist/bediz-site
```

Visit [the local preview](http://127.0.0.1:8080/). Check the hero, navigation, video controls, written instructions and platform-specific download choices. The automated local check covers nine pages at six widths, image decoding, internal destinations, horizontal overflow, the mobile menu, simulated touch input and keyboard navigation in the product tours and homepage previews. It checks that the sample albums fit, that feature search narrows and clears results, and that every feature link resolves. Preview images are in `dist/website-check`.

## Keep the feature guide current

Edit `website/features.py` to add a tool or revise a platform note. Each category key is a public link, so keep it stable. The introductory count is calculated from the entries. Update the expected total in `website/check.cjs` when adding or removing entries. Check copy against the released version of `src/help_topics.rs`.

The homepage uses Bediz screenshots for the annotation controls. The other examples in `website/previews.py` illustrate recording layouts, scroll directions and sample PDF layouts with local data. They never request screen access.

## Produce app images and lessons

Use a GPU-capable machine and the Bediz version you intend to show. The optional renderer uses the app’s UI code, a generated sample dashboard and a temporary library. It renders the workspace off screen. This keeps real projects, filenames and desktop notifications out of the examples.

```sh
BEDIZ_SHOWCASE_DIR="$PWD/dist/screens" cargo test --offline --locked --bin myimage render_showcase -- --ignored --test-threads=1
node website/render.cjs dist/screens dist/media-preview
```

On Windows, set `$env:BEDIZ_SHOWCASE_DIR = "$PWD\dist\screens"` in PowerShell before running the Cargo command. Use a Windows build in Parallels to prepare Microsoft Store imagery. Review it on Windows and check Partner Center requirements before submission. Keep Mac examples separate.

The compositor uses local Chromium and FFmpeg with the H.264 encoder. It reads `website/lessons.json`. Each step names a screen, the target’s x and y coordinates on a 640 × 400 reference view, a zoom factor and the instruction. The same text appears beneath the animation and in the HTML instructions. Plan four seconds per step. Check each pointer location, menu label and line of text after UI changes. The clips have no audio.

Copy approved images and videos into `website/assets` only when ready to publish. Keep the graphic and text versions of each lesson in sync. Update the version, build number, release summary, homepage label and lesson version in `website/build.py` at release time. Verify GitHub asset names and checksum files before directing users to the new downloads.

## Publish and verify

1. Generate a clean output tree and run the local checks. Package only `dist/bediz-site`. Keep the example source images, diagnostics, signing material and test projects out of the deployment.
2. The two Bediz hostnames have a dedicated Nginx configuration under [website/deploy](../website/deploy/). The bootstrap file is for initial certificate issuance. The active configuration serves the certificate for both names and retains the ACME challenge path for renewals.
3. Upload to a new versioned folder under `/var/www/bediz/releases`. Verify the transfer checksum and point `/var/www/bediz/current` at the new folder using an atomic symlink replacement. A static site update needs no Nginx restart. Keep the previous release available for rollback.
4. Run `node website/check.cjs --live` against the public pages with H.264 playback available. Verify HTTPS redirects, both checksum links, the four downloads, Microsoft Store and support separately. If a check fails, restore the previous symlink and investigate.
