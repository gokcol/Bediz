# Bediz privacy policy

Updated 28 December 2026

Bediz is a desktop capture and annotation app by Orhan Gökçöl for macOS and
Windows. These notes cover the GitHub, Microsoft Store and Mac App Store
editions. Where an edition differs, the difference is stated.

## Step Recorder and search

Step Recorder starts only when you choose a display and start recording.
On click mode samples the primary mouse button and pointer location. Each
recorded click saves the entire selected display and editable markers in a
local album. In Manual mode only Add step captures a screenshot. An optional
delay can capture what appears after the click. Pause cancels a pending delay.
It does not log keystrokes. Screenshots can include messages, notifications
and anything typed on screen. Pause before showing private content. Done
ends the session and keeps saved steps in the Albums folder.

Search inside and duplicate review process stored images and rendered projects
on your computer when you start a scan. The scan does not create a permanent
text index or send images or matches to a service. Bediz keeps a limited
amount of recognized text and small previews in memory for faster repeat
searches and browsing. Use Settings → Library → Clear search index to
discard recognized text. Quitting Bediz also clears these caches. Review matches yourself
before removing any files. Annotation favorites store style information in
your local preferences.

## Screen recording, microphone and camera

Recording starts only when you choose what to record and start it. A recording
contains everything shown in the selected display, window or area for as long
as it runs, including notifications and anything you type on screen.

Sound follows the audio source selected in the recording options: Off, System
audio or Microphone. System audio records what your computer plays. Microphone records your microphone, and your
operating system asks for permission first. On macOS, the optional camera
overlay shows a live preview and places your camera picture in the video; the
camera is used only while the overlay is enabled, and macOS asks for permission
first. Bediz does not record audio or use the camera outside a recording or
its preview.

Recordings, video projects, subtitles and exported videos are saved as files in
the folder you choose. They are not uploaded. A recording in progress is kept
in a temporary folder until it is saved.

## Subtitles from speech (macOS)

Create subtitles uses Apple's on-device speech recognition on the audio of the
video you select. The audio and the resulting text stay on your Mac. If the
language you choose is not installed, macOS downloads that language's speech
model from Apple before transcription starts. That download is a request from
your Mac to Apple and is governed by Apple's privacy policy; Bediz does not
send your audio, video or subtitles with it.

## Find private details

Find private details scans the image you have open, on your computer, when you
start it. It uses the operating system's on-device text recognition and face
detection to suggest areas to blur or cover: faces, email addresses, phone
numbers, payment card numbers and private form fields. It locates faces; it
does not identify people or store face data. Suggestions are held in memory for
your review and are discarded when you close the review. Nothing is changed
until you apply the suggestions you select, and the scan can miss details, so
check the result before sharing.

## Automatic scrolling

Auto-scroll captures a long page by scrolling the window you selected and
capturing each view. On macOS, the GitHub edition can use Accessibility access,
if you grant it in System Settings, to locate the selected window's scroll area
and scrollbar and to scroll it during a scrolling capture. The Mac App Store
edition does not use Accessibility access. On Windows, Bediz sends scroll-wheel input to the
selected window.

## On-device processing

Background removal processes your image locally. Keep subject uses Apple
Vision on Mac. Match edges uses the colors around the selected area.
The project retains the underlying pixels, so someone with the editable
project can remove the mask. Export a flattened image to share the result.

Smart album rules, including any filename terms, are saved in local preferences.
Storage totals use local Library information.

Bediz processes screen captures, images, editable projects, SVG stamps and
signature artwork on your computer. Screen content can contain personal or
confidential information. You choose what to capture, open, copy, save or export.
The app does not upload that content to the developer or a Bediz server.
Extract text uses the operating system’s on-device text recognition on your
selected region, or the whole visible image when no region is selected.
Recognized text is held in memory for review and is
placed on the clipboard only when you choose Copy text. Capture Now’s Text mode
copies recognized text directly after your screen-region capture action, without
saving an image or project. Bediz does not upload the selected pixels or
recognized text.

It does not require an account and contains no advertising, analytics or
automatic crash-report uploads.

Capture requires the permissions provided by your operating system. Clipboard
actions place the image or selected content on the system clipboard, where other
applications and any clipboard-sync service you enable may access it.
The SVG stamp designer copies a prompt for you to use with an AI service of your
choice; Bediz does not send that prompt or your images to an AI service itself.

## Local files and recovery

For Recently deleted, Bediz can keep read handles for the current Undo batch
and up to 50 previous files from this session. The handles can keep file data
on disk even after you empty the system Trash. Clear history, change the
storage folder or quit Bediz to release them. Restoration copies data back
to its original location and leaves any system Trash copy in place.
Bediz does not scan the system Trash.

Bediz stores preferences, recent paths, favorites, custom stamps, signature
artwork and presets locally. Autosave stores separate recovery copies of
unfinished work, including image content and editable annotations. Recovery
copies can therefore contain sensitive information. You may recover or discard
them through the app.

Captures and projects default to `Pictures/MyImage`; you can change the folder.
On Windows, preferences are under `%APPDATA%\MyImage\MyImage\config` and local
assets/recovery under `%LOCALAPPDATA%\MyImage\MyImage\data`. On macOS these use
`~/Library/Application Support/com.MyImage.MyImage`. The Mac App Store edition
runs in Apple's app sandbox: captures and projects default to `Documents/Bediz`
and preferences are under `Library/Application Support/Bediz Store`, both inside
the app's own container, and it can reach other folders only after you choose
them. Temporary files may be created during editing, capture, recording and
export. The app does not separately encrypt
these files; protection depends on your OS permissions and disk encryption.

Uninstalling the app does not intentionally delete captures and projects saved
in Pictures/MyImage or another folder you choose. The Microsoft Store edition
uses standard MSIX app-data handling: newly created preferences, stamps and
recovery files may be stored privately by Windows and removed on package
uninstall or reset. Save unfinished work as a .myimage project before removing
the Store edition. The installer/portable edition does not intentionally delete
its shared application data on uninstall. Delete unwanted files yourself or use the app's
Move to Trash/recovery-discard controls. Backups, network drives and cloud-synced
folders you use are governed by those services and your settings.

## Update checks

What's New displays bundled release notes without a network request.
Direct downloads on macOS and Windows check GitHub's public release API. GitHub receives
ordinary connection information such as your IP address and the app's update-check
user agent. Store-installed Windows copies query Microsoft Store services using
their package identity. Images, project contents, recognized text and file paths
are not sent with these checks. Optional daily background checks are off by default.
You can enable or disable them in Check for Updates. Check times, the last
viewed release and dismissed update notices are stored locally.

The Mac App Store edition contains no update check; updates arrive through the
App Store.

Update buttons open a GitHub download or release page in your browser, the Microsoft Store
listing or the Mac App Store listing. Bediz does not automatically download or install an update itself.

## External links

Opening source, release, attribution or privacy links uses your web browser.
GitHub or the destination site then processes the request under its own privacy
policy. Bediz does not attach image contents to those links. Store download,
update and diagnostic processing is governed by Microsoft's policies.

## Contact and changes

For privacy and support questions, email
[orhan.gokcol@hotmail.com](mailto:orhan.gokcol@hotmail.com).
Do not include confidential images or personal information in public issues.
Changes to this policy will be published here with an updated effective date.
