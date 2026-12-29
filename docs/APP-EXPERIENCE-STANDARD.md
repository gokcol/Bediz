# About, What’s New, updates and feedback

Applies to Bediz, Ashina, Tapp Find, Seyir, 7TXT and Yedit. Bediz is the first implementation. This is a product convention for the family. Each app keeps its artwork, typography, accent and native window controls.

| Product | About description |
| --- | --- |
| Bediz | Screen capture and annotation |
| Ashina | PDF editing and annotation |
| Tapp Find | File search |
| Seyir | Photo viewing and editing |
| 7TXT | Text editor |
| Yedit | Code editor |

## Where to find things

- On macOS start the application menu with **About [app]**, **What’s New**, **Check for Updates…**, a separator and **Settings…** (Command + comma). Keep the usual Services, Hide and Quit commands. The Mac App Store edition substitutes **Open Mac App Store** for the check.
- On Windows use Help or the existing app menu. Group **Help & tutorials**, **What’s New**, **Check for Updates…**, a separator and **About [app]**. Keep existing shortcuts and the app's Help entry points.
- Route alternate menus and command palettes to the same actions. Keep rating inside About and What’s New. A user can read the notes without checking for an update.

## About card

Aim for about 430 logical pixels across, with a softly tinted header, the actual application icon, name, one-line description and **Version x.y.z · Build n**. Omit an unavailable build. Copy the product, version and build as text with one labeled button and show brief confirmation. Keep support and privacy reachable.

Use three full-width rows with a leading icon, title, short secondary line and a trailing chevron for internal navigation or an outward arrow for external links.

1. **What’s New** — Highlights of this version
2. The update action for the installed edition
3. One voluntary feedback action for that edition

Place the edition label and **Close** in a fixed footer. Provide a visible close control and Escape. Keep the body scrollable on short windows. Support Tab, keyboard activation, touch, light and dark themes. Replace an information view when switching between them. Never stack dialogs or steal focus during capture, editing, recording or another task.

## Which service to use

| Installed copy | Update action and detail | Feedback action |
| --- | --- | --- |
| Direct Mac or Windows download, including portable | **Check for Updates…** · Check GitHub releases | **Star on GitHub** · Open the project page |
| Microsoft Store | **Check for Updates…** · Check through Microsoft Store | **Rate on Microsoft Store** · Share your experience |
| Mac App Store | **Open Mac App Store** · Updates are managed by the App Store | **Rate on the Mac App Store** · Share your experience |

Determine the edition from the build and package identity. Keep each app’s own repository, listing identifiers, product name and version metadata together. Never fall back from a Store check to a third-party updater. Verify Store eligibility before requesting Windows package updates. A sideloaded package without Store eligibility should explain that limitation. For an unpublished destination omit the unavailable action.

Stars open the repository. Reviews open the appropriate official review page, with the product listing as a fallback. Never submit a rating, require a positive review, track clicks or open an unsolicited feedback prompt.

## What’s New and update checks

Bundle the installed release and recent history. Show the current version first with short, user-facing **New**, **Improved** and **Fixed** groups, each with its own icon. Skip empty groups and filter platform-specific details. Keep previous releases collapsed and available offline. Promote a new release with a quiet indicator. Leave the workspace usable.

Manual checks run in the background and report checking, current, available or unable to check. Offer retry and an official release or Store link. Direct downloads compare stable versions numerically including build, verify a compatible asset and restrict destinations to the official repository. Untrusted release text is plain text. Download and installation require explicit action. Store-managed automatic updates remain under the user's OS settings.

Where supported, an optional daily check starts off disabled. Throttle attempts including failures to once per 24 hours. Avoid overlapping requests, bound response sizes and timeouts, and display a small dismissible update badge. Send no documents or project paths. Never report a failed check as current. Mac App Store builds have no independent update checks.

## Adoption checklist

- Verify menu labels, copy feedback and edition routing on each supported installation type. Check keyboard dismissal and small windows at increased text scale.
- Disconnect the network and read current and previous notes. Test available, current, missing package, malformed response, timeout, retry and dismissal.
- Check that launching an app, reading notes and returning to the workspace cannot open a browser or Store. Test while recording or editing. Check that all builds show their own version and no other app's links.
- Before shipping, update the bundled notes and version metadata, confirm the public assets and review links, and check the app's privacy disclosure.

Platform references include [Apple menu conventions](https://developer.apple.com/design/human-interface-guidelines/the-menu-bar), [App Store distribution](https://developer.apple.com/app-store/review/guidelines/), [Apple review links](https://developer.apple.com/documentation/storekit/requesting-app-store-reviews), [Microsoft Store links](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-store-app) and [Store package updates](https://learn.microsoft.com/en-us/windows/msix/store-developer-package-update).
